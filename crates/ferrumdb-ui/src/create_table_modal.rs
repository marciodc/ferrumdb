use crate::alter_column_modal::data_types_for_driver;
use crate::app::FerrumDbApp;
use ferrumdb_core::DriverKind;
use gpui_kit::Focusable as _;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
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
    driver: &DriverKind,
    table_name_input: &Entity<InputState>,
    columns: &[CreateColumnDraft],
    type_dropdown_row: Option<usize>,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let bg = theme.background;
    let sidebar_bg = theme.sidebar;
    let border_color = theme.border;
    let hover_bg = theme.accent;
    let muted = theme.muted_foreground;
    let type_options = data_types_for_driver(driver);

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
                            let is_dd_open = type_dropdown_row == Some(idx);
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .flex_1()
                                                .child(Input::new(&col.name_input).small()),
                                        )
                                        .child(
                                            div()
                                                .w(px(160.))
                                                .flex()
                                                .items_center()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .child(Input::new(&col.type_input).small()),
                                                )
                                                .child(
                                                    Button::new(("col-type-dd", idx))
                                                        .ghost()
                                                        .small()
                                                        .icon(IconName::ChevronDown)
                                                        .tooltip("Selecionar tipo de dados")
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                this.create_table_type_dropdown =
                                                                    if this.create_table_type_dropdown
                                                                        == Some(idx)
                                                                    {
                                                                        None
                                                                    } else {
                                                                        Some(idx)
                                                                    };
                                                                cx.notify();
                                                            },
                                                        )),
                                                ),
                                        )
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
                                                    this.create_table_type_dropdown = None;
                                                    this.remove_create_table_column(idx, cx);
                                                })),
                                        ),
                                )
                                .when(is_dd_open, |el| {
                                    el.child(
                                        div()
                                            .id(("create-col-type-list", idx))
                                            .max_h(px(140.))
                                            .overflow_y_scroll()
                                            .bg(bg)
                                            .border_1()
                                            .border_color(border_color)
                                            .rounded_sm()
                                            .shadow_md()
                                            .flex()
                                            .flex_wrap()
                                            .gap_1()
                                            .p_1p5()
                                            .children(type_options.iter().enumerate().map(
                                                |(ti, dtype)| {
                                                    let val = (*dtype).to_string();
                                                    div()
                                                        .id(("create-col-dtype", idx * 100 + ti))
                                                        .px_2()
                                                        .py_0p5()
                                                        .rounded_sm()
                                                        .border_1()
                                                        .border_color(border_color)
                                                        .text_xs()
                                                        .cursor_pointer()
                                                        .hover(move |s| s.bg(hover_bg))
                                                        .on_click(cx.listener(
                                                            move |this, _, window, cx| {
                                                                if let Some(draft) =
                                                                    this.create_table_cols.get(idx)
                                                                {
                                                                    let ti_ent =
                                                                        draft.type_input.clone();
                                                                    ti_ent.update(
                                                                        cx,
                                                                        |input, cx| {
                                                                            input.set_value(
                                                                                val.clone(),
                                                                                window,
                                                                                cx,
                                                                            );
                                                                        },
                                                                    );
                                                                    let handle = ti_ent
                                                                        .read(cx)
                                                                        .focus_handle(cx);
                                                                    window.focus(&handle, cx);
                                                                }
                                                                this.create_table_type_dropdown =
                                                                    None;
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child(*dtype)
                                                },
                                            )),
                                    )
                                })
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
