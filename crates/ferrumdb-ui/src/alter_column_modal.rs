use crate::app::FerrumDbApp;
use ferrumdb_core::DriverKind;
use gpui_kit::Focusable as _;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

pub(crate) fn data_types_for_driver(driver: &DriverKind) -> &'static [&'static str] {
    match driver {
        DriverKind::PostgreSql => &[
            "integer",
            "bigint",
            "smallint",
            "serial",
            "bigserial",
            "numeric(10,2)",
            "real",
            "double precision",
            "boolean",
            "varchar(255)",
            "text",
            "char(1)",
            "uuid",
            "date",
            "time",
            "timestamp",
            "timestamptz",
            "json",
            "jsonb",
            "bytea",
        ],
        DriverKind::MySql | DriverKind::MariaDb => &[
            "INT",
            "BIGINT",
            "SMALLINT",
            "TINYINT(1)",
            "DECIMAL(10,2)",
            "FLOAT",
            "DOUBLE",
            "BOOLEAN",
            "VARCHAR(255)",
            "TEXT",
            "LONGTEXT",
            "CHAR(1)",
            "DATE",
            "TIME",
            "DATETIME",
            "TIMESTAMP",
            "JSON",
            "BLOB",
        ],
        DriverKind::Oracle => &[
            "NUMBER",
            "NUMBER(10)",
            "NUMBER(10,2)",
            "BINARY_FLOAT",
            "BINARY_DOUBLE",
            "VARCHAR2(255)",
            "NVARCHAR2(255)",
            "CHAR(1)",
            "CLOB",
            "BLOB",
            "RAW(16)",
            "DATE",
            "TIMESTAMP",
            "TIMESTAMP WITH TIME ZONE",
        ],
        _ => &[
            "INTEGER",
            "TEXT",
            "REAL",
            "BLOB",
            "NUMERIC",
            "BOOLEAN",
            "DATE",
            "DATETIME",
            "VARCHAR(255)",
        ],
    }
}

/// Renders the DBeaver-style Add/Edit Column (`ALTER TABLE`) dialog.
#[allow(clippy::too_many_arguments)]
pub fn render_alter_column_modal(
    is_edit: bool,
    table_name: &str,
    driver: &DriverKind,
    name_input: &Entity<InputState>,
    type_input: &Entity<InputState>,
    default_input: &Entity<InputState>,
    nullable: bool,
    type_dropdown_open: bool,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let locale = crate::app::current_locale(cx);
    let bg = theme.background;
    let sidebar_bg = theme.sidebar;
    let border_color = theme.border;
    let hover_bg = theme.accent;
    let title = if is_edit {
        ferrumdb_core::tf(locale, "col_modal.title_edit", &[("table", table_name)])
    } else {
        ferrumdb_core::tf(locale, "col_modal.title_new", &[("table", table_name)])
    };
    let submit_label = if is_edit {
        ferrumdb_core::t(locale, "col_modal.submit_edit")
    } else {
        ferrumdb_core::t(locale, "col_modal.submit_new")
    };
    let type_options = data_types_for_driver(driver);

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
                .on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if this.alter_col_type_dropdown_open {
                        this.alter_col_type_dropdown_open = false;
                        cx.notify();
                    }
                }))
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
                                .child(div().w(px(110.)).text_xs().font_semibold().child(ferrumdb_core::t(locale, "col_modal.name")))
                                .child(div().flex_1().child(Input::new(name_input).small())),
                        )
                        .child(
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
                                                .w(px(110.))
                                                .text_xs()
                                                .font_semibold()
                                                .child(ferrumdb_core::t(locale, "col_modal.data_type")),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .flex()
                                                .items_center()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .child(Input::new(type_input).small()),
                                                )
                                                .child(
                                                    Button::new("alter-col-type-dropdown")
                                                        .ghost()
                                                        .small()
                                                        .icon(IconName::ChevronDown)
                                                        .tooltip(ferrumdb_core::t(locale, "col_modal.select_type_tip"))
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            cx.stop_propagation();
                                                            this.alter_col_type_dropdown_open =
                                                                !this.alter_col_type_dropdown_open;
                                                            cx.notify();
                                                        })),
                                                ),
                                        ),
                                )
                                .when(type_dropdown_open, |el| {
                                    el.child(
                                        div()
                                            .ml(px(118.))
                                            .id("alter-col-type-list")
                                            .max_h(px(160.))
                                            .overflow_y_scroll()
                                            .bg(bg)
                                            .border_1()
                                            .border_color(border_color)
                                            .rounded_sm()
                                            .shadow_md()
                                            .flex()
                                            .flex_col()
                                            .children(type_options.iter().enumerate().map(
                                                |(i, dtype)| {
                                                    let val = (*dtype).to_string();
                                                    div()
                                                        .id(("alter-col-dtype", i))
                                                        .px_2p5()
                                                        .py_1()
                                                        .text_xs()
                                                        .cursor_pointer()
                                                        .hover(move |s| s.bg(hover_bg))
                                                        .on_click(cx.listener(
                                                            move |this, _, window, cx| {
                                                                cx.stop_propagation();
                                                                this.alter_col_type_input.update(
                                                                    cx,
                                                                    |input, cx| {
                                                                        input.set_value(
                                                                            val.clone(),
                                                                            window,
                                                                            cx,
                                                                        );
                                                                    },
                                                                );
                                                                let handle = this
                                                                    .alter_col_type_input
                                                                    .read(cx)
                                                                    .focus_handle(cx);
                                                                window.focus(&handle, cx);
                                                                this.alter_col_type_dropdown_open =
                                                                    false;
                                                                cx.notify();
                                                            },
                                                        ))
                                                        .child(*dtype)
                                                },
                                            )),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .w(px(110.))
                                        .text_xs()
                                        .font_semibold()
                                        .child(ferrumdb_core::t(locale, "col_modal.default_val")),
                                )
                                .child(div().flex_1().child(Input::new(default_input).small())),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .w(px(110.))
                                        .text_xs()
                                        .font_semibold()
                                        .child(ferrumdb_core::t(locale, "col_modal.not_null")),
                                )
                                .child(
                                    Button::new("alter-col-nullable-toggle")
                                        .small()
                                        .when(!nullable, |b| b.primary())
                                        .when(nullable, |b| b.ghost())
                                        .label(if nullable {
                                            "Opcional (NULL)"
                                        } else {
                                            "NOT NULL"
                                        })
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
                                .label(ferrumdb_core::t(locale, "common.cancel"))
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

#[cfg(test)]
mod tests {
    use super::data_types_for_driver;
    use ferrumdb_core::DriverKind;

    #[test]
    fn returns_driver_specific_data_types() {
        assert!(data_types_for_driver(&DriverKind::PostgreSql).contains(&"uuid"));
        assert!(data_types_for_driver(&DriverKind::MySql).contains(&"DATETIME"));
        assert!(data_types_for_driver(&DriverKind::Sqlite).contains(&"INTEGER"));
    }
}
