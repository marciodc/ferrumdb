use crate::app::FerrumDbApp;
use ferrumdb_core::{ExportEncoding, ExportFormat};
use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Icon, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::path::PathBuf;

/// State for the configurable DBeaver-style DataTransfer Export modal.
pub struct ExportModalState {
    pub open: bool,
    pub format: ExportFormat,
    pub delimiter: char,
    pub quote: char,
    pub null_input: Entity<InputState>,
    pub include_header: bool,
    pub encoding: ExportEncoding,
    pub target_path: Option<PathBuf>,
    pub table_name: String,
    pub stream_from_db: bool,
}

impl ExportModalState {
    pub fn new(window: &mut Window, cx: &mut Context<FerrumDbApp>) -> Self {
        let null_input = cx.new(|cx| InputState::new(window, cx).placeholder("(vazio)"));
        Self {
            open: false,
            format: ExportFormat::Csv,
            delimiter: ',',
            quote: '"',
            null_input,
            include_header: true,
            encoding: ExportEncoding::Utf8,
            target_path: None,
            table_name: "exported_table".to_string(),
            stream_from_db: false,
        }
    }
}

pub fn render_export_modal(
    state: &ExportModalState,
    row_count: usize,
    col_count: usize,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let locale = crate::app::current_locale(cx);
    let card_bg = theme.background;
    let border_color = theme.border;
    let muted = theme.muted_foreground;
    let subtle_bg = theme.secondary;

    let path_label = state
        .target_path
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| ferrumdb_core::t(locale, "export.no_file").to_string());

    div()
        .id("export-modal-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x00000088))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_export_modal(cx);
        }))
        .child(
            div()
                .id("export-modal-card")
                .w(px(560.))
                .max_w(px(620.))
                .bg(card_bg)
                .border_1()
                .border_color(border_color)
                .rounded_lg()
                .shadow_lg()
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pb_2()
                        .border_b_1()
                        .border_color(border_color)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(Icon::new(IconName::Download).size_4())
                                .child(
                                    div()
                                        .text_base()
                                        .font_semibold()
                                        .child(ferrumdb_core::t(locale, "export.title")),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(muted)
                                        .child(format!("{row_count} linhas × {col_count} colunas")),
                                ),
                        )
                        .child(
                            Button::new("export-modal-close")
                                .ghost()
                                .xsmall()
                                .label("×")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_export_modal(cx);
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_xs().font_semibold().child(ferrumdb_core::t(locale, "export.output_format")))
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap_1()
                                .children(ExportFormat::ALL.iter().enumerate().map(|(i, fmt)| {
                                    let f = *fmt;
                                    let active = state.format == f;
                                    let btn = Button::new(("export-fmt", i))
                                        .xsmall()
                                        .label(f.label());
                                    if active { btn.primary() } else { btn.outline() }.on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            this.set_export_format(f, cx);
                                        }),
                                    )
                                })),
                        ),
                )
                .when(state.format == ExportFormat::Csv, |el| {
                    el.child(
                        div()
                            .p_3()
                            .rounded_md()
                            .bg(subtle_bg)
                            .border_1()
                            .border_color(border_color)
                            .flex()
                            .flex_col()
                            .gap_2p5()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(div().text_xs().child(ferrumdb_core::t(locale, "export.delimiter")))
                                    .child(div().flex().gap_1().children(
                                        [
                                            (',', ferrumdb_core::t(locale, "export.delim_comma")),
                                            (';', ferrumdb_core::t(locale, "export.delim_semicolon")),
                                            ('\t', ferrumdb_core::t(locale, "export.delim_tab")),
                                            ('|', ferrumdb_core::t(locale, "export.delim_pipe")),
                                        ]
                                            .into_iter()
                                            .enumerate()
                                            .map(|(i, (ch, lbl))| {
                                                let active = state.delimiter == ch;
                                                let btn = Button::new(("exp-delim", i)).xsmall().label(lbl);
                                                if active { btn.primary() } else { btn.outline() }.on_click(
                                                    cx.listener(move |this, _, _, cx| {
                                                        this.export_modal.delimiter = ch;
                                                        cx.notify();
                                                    }),
                                                )
                                            }),
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(div().text_xs().child(ferrumdb_core::t(locale, "export.quote_char")))
                                    .child(div().flex().gap_1().children(
                                        [('"', "Aspas duplas (\")"), ('\'', "Aspas simples (')")]
                                            .into_iter()
                                            .enumerate()
                                            .map(|(i, (ch, lbl))| {
                                                let active = state.quote == ch;
                                                let btn = Button::new(("exp-quote", i)).xsmall().label(lbl);
                                                if active { btn.primary() } else { btn.outline() }.on_click(
                                                    cx.listener(move |this, _, _, cx| {
                                                        this.export_modal.quote = ch;
                                                        cx.notify();
                                                    }),
                                                )
                                            }),
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(div().text_xs().child(ferrumdb_core::t(locale, "export.null_repr")))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .child(div().w(px(140.)).child(Input::new(&state.null_input).xsmall()))
                                            .child(
                                                Button::new("exp-null-preset-null")
                                                    .outline()
                                                    .xsmall()
                                                    .label("NULL")
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.export_modal.null_input.update(cx, |st, cx| {
                                                            st.set_value("NULL".to_string(), window, cx);
                                                        });
                                                    })),
                                            )
                                            .child(
                                                Button::new("exp-null-preset-empty")
                                                    .outline()
                                                    .xsmall()
                                                    .label(ferrumdb_core::t(locale, "export.empty_val"))
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.export_modal.null_input.update(cx, |st, cx| {
                                                            st.set_value(String::new(), window, cx);
                                                        });
                                                    })),
                                            ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(div().text_xs().child(ferrumdb_core::t(locale, "export.include_header")))
                                    .child({
                                        let btn = Button::new("exp-header-toggle").xsmall().label(
                                            if state.include_header {
                                                ferrumdb_core::t(locale, "export.yes_checked")
                                            } else {
                                                ferrumdb_core::t(locale, "export.no")
                                            },
                                        );
                                        if state.include_header {
                                            btn.primary()
                                        } else {
                                            btn.outline()
                                        }
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.export_modal.include_header =
                                                !this.export_modal.include_header;
                                            cx.notify();
                                        }))
                                    }),
                            ),
                    )
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(div().text_xs().font_semibold().child(ferrumdb_core::t(locale, "export.encoding")))
                        .child(div().flex().gap_1().children(
                            ExportEncoding::ALL.iter().enumerate().map(|(i, enc)| {
                                let e = *enc;
                                let active = state.encoding == e;
                                let btn = Button::new(("exp-enc", i)).xsmall().label(e.label());
                                if active { btn.primary() } else { btn.outline() }.on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        this.export_modal.encoding = e;
                                        cx.notify();
                                    }),
                                )
                            }),
                        )),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .child(div().text_xs().font_semibold().child(ferrumdb_core::t(locale, "export.data_source")))
                        .child({
                            let btn = Button::new("exp-stream-toggle").xsmall().label(
                                if state.stream_from_db {
                                    "✓ Tudo do banco (cursor/stream)"
                                } else {
                                    "Somente grid carregado"
                                },
                            );
                            if state.stream_from_db {
                                btn.primary()
                            } else {
                                btn.outline()
                            }
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.export_modal.stream_from_db = !this.export_modal.stream_from_db;
                                cx.notify();
                            }))
                        }),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_xs().font_semibold().child(ferrumdb_core::t(locale, "export.target_file")))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .px_2p5()
                                        .py_1p5()
                                        .rounded_sm()
                                        .border_1()
                                        .border_color(border_color)
                                        .text_xs()
                                        .text_color(muted)
                                        .overflow_x_hidden()
                                        .child(path_label),
                                )
                                .child(
                                    Button::new("exp-choose-path")
                                        .outline()
                                        .small()
                                        .label(ferrumdb_core::t(locale, "export.choose_file"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.choose_export_target_path(window, cx);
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
                        .pt_2()
                        .border_t_1()
                        .border_color(border_color)
                        .child(
                            Button::new("exp-cancel")
                                .outline()
                                .small()
                                .label(ferrumdb_core::t(locale, "common.cancel"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_export_modal(cx);
                                })),
                        )
                        .child(
                            Button::new("exp-copy-clip")
                                .outline()
                                .small()
                                .label(ferrumdb_core::t(locale, "export.copy_clipboard"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.export_modal_copy_clipboard(cx);
                                })),
                        )
                        .child(
                            Button::new("exp-save-file")
                                .primary()
                                .small()
                                .label(ferrumdb_core::t(locale, "export.export_file"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.export_modal_save_file(window, cx);
                                })),
                        ),
                ),
        )
}
