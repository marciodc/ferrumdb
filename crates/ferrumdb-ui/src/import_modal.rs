use crate::app::FerrumDbApp;
use ferrumdb_core::ImportColumnMapping;
use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Icon, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

const IMPORT_TYPES: &[&str] = &["TEXT", "INTEGER", "REAL", "BOOLEAN", "TIMESTAMP"];

/// State for the configurable CSV Import modal with preview and column mapping.
pub struct ImportModalState {
    pub open: bool,
    pub raw_csv: String,
    pub parsed_rows: Vec<Vec<String>>,
    pub table_input: Entity<InputState>,
    pub delimiter: char,
    pub has_header: bool,
    pub create_table: bool,
    pub columns: Vec<ImportColumnMapping>,
    pub col_target_inputs: Vec<Entity<InputState>>,
    pub parse_error: Option<String>,
    pub use_transaction: bool,
    pub stop_on_error: bool,
    pub last_report: Option<ferrumdb_core::CsvImportReport>,
}

impl ImportModalState {
    pub fn new(window: &mut Window, cx: &mut Context<FerrumDbApp>) -> Self {
        let table_input = cx.new(|cx| InputState::new(window, cx).placeholder("nome_da_tabela"));
        Self {
            open: false,
            raw_csv: String::new(),
            parsed_rows: Vec::new(),
            table_input,
            delimiter: ',',
            has_header: true,
            create_table: true,
            columns: Vec::new(),
            col_target_inputs: Vec::new(),
            parse_error: None,
            use_transaction: true,
            stop_on_error: true,
            last_report: None,
        }
    }
}

pub fn next_import_type(current: &str) -> String {
    let idx = IMPORT_TYPES
        .iter()
        .position(|t| t.eq_ignore_ascii_case(current))
        .unwrap_or(0);
    IMPORT_TYPES[(idx + 1) % IMPORT_TYPES.len()].to_string()
}

pub fn render_import_modal(
    state: &ImportModalState,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let locale = crate::app::current_locale(cx);
    let card_bg = theme.background;
    let border_color = theme.border;
    let muted = theme.muted_foreground;
    let subtle_bg = theme.secondary;

    let data_start = if state.has_header && !state.parsed_rows.is_empty() {
        1
    } else {
        0
    };
    let total_data_rows = state.parsed_rows.len().saturating_sub(data_start);
    let preview_rows = state
        .parsed_rows
        .iter()
        .skip(data_start)
        .take(6)
        .cloned()
        .collect::<Vec<_>>();

    div()
        .id("import-modal-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x00000088))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_import_modal(cx);
        }))
        .child(
            div()
                .id("import-modal-card")
                .w(px(760.))
                .max_w(px(840.))
                .h(px(580.))
                .max_h(px(660.))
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
                                .child(Icon::new(IconName::Upload).size_4())
                                .child(
                                    div()
                                        .text_base()
                                        .font_semibold()
                                        .child(ferrumdb_core::t(locale, "import.title")),
                                )
                                .child(div().text_xs().text_color(muted).child(format!(
                                    "{total_data_rows} linhas de dados · {} colunas",
                                    state.columns.len()
                                ))),
                        )
                        .child(
                            Button::new("import-modal-close")
                                .ghost()
                                .xsmall()
                                .label("×")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_import_modal(cx);
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .child(div().text_xs().font_semibold().child(ferrumdb_core::t(locale, "import.table")))
                                .child(div().w(px(180.)).child(Input::new(&state.table_input).xsmall())),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(div().text_xs().font_semibold().child(ferrumdb_core::t(locale, "import.delimiter")))
                                .children(
                                    [(',', ","), (';', ";"), ('\t', "Tab"), ('|', "|")]
                                        .into_iter()
                                        .enumerate()
                                        .map(|(i, (ch, lbl))| {
                                            let active = state.delimiter == ch;
                                            let btn = Button::new(("imp-delim", i)).xsmall().label(lbl);
                                            if active { btn.primary() } else { btn.outline() }
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    this.set_import_delimiter(ch, window, cx);
                                                }))
                                        }),
                                ),
                        )
                        .child({
                            let btn = Button::new("imp-has-header").xsmall().label(
                                if state.has_header {
                                    ferrumdb_core::t(locale, "import.header_yes")
                                } else {
                                    ferrumdb_core::t(locale, "import.header_no")
                                },
                            );
                            if state.has_header {
                                btn.primary()
                            } else {
                                btn.outline()
                            }
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_import_has_header(window, cx);
                            }))
                        })
                        .child({
                            let btn = Button::new("imp-create-tbl").xsmall().label(
                                if state.create_table {
                                    "✓ CREATE TABLE"
                                } else {
                                    "Apenas INSERT"
                                },
                            );
                            if state.create_table {
                                btn.primary()
                            } else {
                                btn.outline()
                            }
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.import_modal.create_table = !this.import_modal.create_table;
                                cx.notify();
                            }))
                        }),
                )
                .when_some(state.parse_error.clone(), |el, err| {
                    el.child(
                        div()
                            .px_2p5()
                            .py_1p5()
                            .rounded_sm()
                            .bg(rgba(0xdc262618))
                            .text_xs()
                            .text_color(rgb(0xdc2626))
                            .child(err),
                    )
                })
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .child(ferrumdb_core::t(locale, "import.col_mapping")),
                )
                .child(
                    div()
                        .h(px(170.))
                        .border_1()
                        .border_color(border_color)
                        .rounded_md()
                        .overflow_hidden()
                        .child(
                            div()
                                .id("import-col-map-scroll")
                                .size_full()
                                .overflow_y_scroll()
                                .p_2()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .px_1()
                                        .pb_1()
                                        .border_b_1()
                                        .border_color(border_color)
                                        .text_xs()
                                        .font_semibold()
                                        .text_color(muted)
                                        .child(div().w(px(56.)).child(ferrumdb_core::t(locale, "import.include")))
                                        .child(div().w(px(170.)).child(ferrumdb_core::t(locale, "import.source")))
                                        .child(div().flex_1().child(ferrumdb_core::t(locale, "import.target_col")))
                                        .child(div().w(px(110.)).child(ferrumdb_core::t(locale, "import.sql_type"))),
                                )
                                .children(state.columns.iter().enumerate().map(|(i, col)| {
                                    let include = col.include;
                                    let src_name = col.source_name.clone();
                                    let dtype = col.data_type.clone();
                                    let target_input = state.col_target_inputs.get(i).cloned();
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .px_1()
                                        .py_0p5()
                                        .child(div().w(px(56.)).child({
                                            let btn = Button::new(("imp-inc", i)).xsmall().label(
                                                if include { "✓" } else { "—" },
                                            );
                                            if include {
                                                btn.primary()
                                            } else {
                                                btn.outline()
                                            }
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                if let Some(c) = this.import_modal.columns.get_mut(i)
                                                {
                                                    c.include = !c.include;
                                                    cx.notify();
                                                }
                                            }))
                                        }))
                                        .child(
                                            div()
                                                .w(px(170.))
                                                .text_xs()
                                                .text_color(muted)
                                                .overflow_x_hidden()
                                                .child(src_name),
                                        )
                                        .child(div().flex_1().when_some(target_input, |el, inp| {
                                            el.child(Input::new(&inp).xsmall())
                                        }))
                                        .child(
                                            div().w(px(110.)).child(
                                                Button::new(("imp-type", i))
                                                    .outline()
                                                    .xsmall()
                                                    .label(dtype)
                                                    .on_click(cx.listener(
                                                        move |this, _, _, cx| {
                                                            if let Some(c) =
                                                                this.import_modal.columns.get_mut(i)
                                                            {
                                                                c.data_type =
                                                                    next_import_type(&c.data_type);
                                                                cx.notify();
                                                            }
                                                        },
                                                    )),
                                            ),
                                        )
                                })),
                        ),
                )
                .child(
                    div()
                        .text_xs()
                        .font_semibold()
                        .child(ferrumdb_core::t(locale, "import.preview_rows")),
                )
                .child(
                    div()
                        .flex_1()
                        .min_h(px(110.))
                        .border_1()
                        .border_color(border_color)
                        .rounded_md()
                        .bg(subtle_bg)
                        .overflow_hidden()
                        .child(
                            div()
                                .id("import-preview-scroll")
                                .size_full()
                                .overflow_scroll()
                                .p_2()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .flex()
                                        .gap_2()
                                        .pb_1()
                                        .border_b_1()
                                        .border_color(border_color)
                                        .children(
                                            state.columns.iter().filter(|c| c.include).map(|col| {
                                                div()
                                                    .w(px(120.))
                                                    .text_xs()
                                                    .font_semibold()
                                                    .overflow_x_hidden()
                                                    .child(format!(
                                                        "{} ({})",
                                                        col.target_name, col.data_type
                                                    ))
                                            }),
                                        ),
                                )
                                .children(preview_rows.into_iter().map(|row| {
                                    div()
                                        .flex()
                                        .gap_2()
                                        .children(state.columns.iter().filter(|c| c.include).map(
                                            |col| {
                                                let val = row
                                                    .get(col.source_index)
                                                    .cloned()
                                                    .unwrap_or_default();
                                                let display = if val.trim().is_empty() {
                                                    "NULL".to_string()
                                                } else {
                                                    val
                                                };
                                                div()
                                                    .w(px(120.))
                                                    .text_xs()
                                                    .text_color(muted)
                                                    .overflow_x_hidden()
                                                    .child(display)
                                            },
                                        ))
                                })),
                        ),
                )
                .when_some(state.last_report.clone(), |card, report| {
                    let color = if report.error_rows > 0 || report.cancelled {
                        theme.warning
                    } else {
                        theme.success
                    };
                    let detail = report
                        .errors
                        .first()
                        .map(|e| format!(" · {e}"))
                        .unwrap_or_default();
                    card.child(
                        div()
                            .p_2()
                            .rounded_md()
                            .border_1()
                            .border_color(color)
                            .text_xs()
                            .text_color(color)
                            .child(ferrumdb_core::tf(
                                locale,
                                "import.report",
                                &[
                                    ("imported", &report.imported_rows.to_string()),
                                    ("skipped", &report.skipped_rows.to_string()),
                                    ("errors", &report.error_rows.to_string()),
                                    ("detail", &detail),
                                ],
                            )),
                    )
                })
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
                            Button::new("imp-tx-toggle")
                                .outline()
                                .small()
                                .label(if state.use_transaction {
                                    ferrumdb_core::t(locale, "transfer.tx_on")
                                } else {
                                    ferrumdb_core::t(locale, "transfer.tx_off")
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.import_modal.use_transaction =
                                        !this.import_modal.use_transaction;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("imp-cancel")
                                .outline()
                                .small()
                                .label(ferrumdb_core::t(locale, "common.cancel"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_import_modal(cx);
                                })),
                        )
                        .child(
                            Button::new("imp-generate")
                                .outline()
                                .small()
                                .label(ferrumdb_core::t(locale, "import.gen_sql"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.submit_import_modal(window, cx);
                                })),
                        )
                        .child(
                            Button::new("imp-run-batches")
                                .primary()
                                .small()
                                .label(ferrumdb_core::t(locale, "import.run_batches"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.execute_import_batches_modal(window, cx);
                                })),
                        ),
                ),
        )
}
