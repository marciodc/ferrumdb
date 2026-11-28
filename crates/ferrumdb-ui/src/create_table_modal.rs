use crate::app::FerrumDbApp;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _};
use gpui_kit::*;

#[derive(Clone)]
pub struct CreateColumnDraft {
    pub name_input: Entity<InputState>,
    pub type_input: Entity<InputState>,
    pub is_pk: bool,
    pub nullable: bool,
}

/// Renders the DBeaver-style Create New Table modal using `generate_table_ddl`.
pub fn render_create_table_modal(
    table_name_input: &Entity<InputState>,
    columns: &[CreateColumnDraft],
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let bg = theme.background;
    let sidebar_bg = theme.sidebar;
    let border_color = theme.border;
    let muted = theme.muted_foreground;

    div()
        .id("create-table-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x00000066))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_create_table_modal(cx);
        }))
        .child(
            div()
                .id("create-table-card")
                .w(px(620.))
                .max_h(px(500.))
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
                        .child(div().text_xs().font_semibold().child("Criar Nova Tabela"))
                        .child(
                            Button::new("close-create-table")
                                .ghost()
                                .small()
                                .icon(IconName::X)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_create_table_modal(cx);
                                })),
                        ),
                )
                .child(
                    div()
                        .id("create-table-body")
                        .flex_1()
                        .overflow_y_scroll()
                        .p_3()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().w(px(120.)).text_xs().font_semibold().child("Nome da tabela:"))
                                .child(div().flex_1().child(Input::new(table_name_input).small())),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(div().text_xs().font_semibold().child("Colunas"))
                                .child(
                                    Button::new("add-create-col")
                                        .ghost()
                                        .small()
                                        .icon(IconName::Plus)
                                        .label("Coluna")
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.add_create_table_column(window, cx);
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_xs()
                                .text_color(muted)
                                .child(div().flex_1().child("Nome"))
                                .child(div().w(px(160.)).child("Tipo"))
                                .child(div().w(px(46.)).child("PK"))
                                .child(div().w(px(58.)).child("Nulo"))
                                .child(div().w(px(28.))),
                        )
                        .children(columns.iter().enumerate().map(|(idx, col)| {
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().flex_1().child(Input::new(&col.name_input).small()))
                                .child(div().w(px(160.)).child(Input::new(&col.type_input).small()))
                                .child(
                                    div().w(px(46.)).child(
                                        Button::new(("col-pk", idx))
                                            .ghost()
                                            .small()
                                            .label(if col.is_pk { "[v]" } else { "[ ]" })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.toggle_create_col_pk(idx, cx);
                                            })),
                                    ),
                                )
                                .child(
                                    div().w(px(58.)).child(
                                        Button::new(("col-null", idx))
                                            .ghost()
                                            .small()
                                            .label(if col.nullable { "[v]" } else { "[ ]" })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.toggle_create_col_nullable(idx, cx);
                                            })),
                                    ),
                                )
                                .child(
                                    Button::new(("col-del", idx))
                                        .ghost()
                                        .small()
                                        .icon(IconName::Trash)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.remove_create_table_column(idx, cx);
                                        })),
                                )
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
                            Button::new("cancel-create-table")
                                .ghost()
                                .small()
                                .label("Cancelar")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_create_table_modal(cx);
                                })),
                        )
                        .child(
                            Button::new("submit-create-table")
                                .small()
                                .icon(IconName::Check)
                                .label("Criar Tabela")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.submit_create_table(cx);
                                })),
                        ),
                ),
        )
}
