use crate::app::FerrumDbApp;
use ferrumdb_core::{
    ConnectionId, DataTransferReport, TransferColumnMapping, TransferMode,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Icon, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// State for the database-to-database Data Transfer wizard modal.
pub struct TransferModalState {
    pub open: bool,
    pub source_query_input: Entity<InputState>,
    pub target_connection_id: Option<ConnectionId>,
    pub target_table_input: Entity<InputState>,
    pub mode: TransferMode,
    pub use_transaction: bool,
    pub columns: Vec<TransferColumnMapping>,
    pub preview_sql: Option<String>,
    pub error: Option<String>,
    pub report: Option<DataTransferReport>,
}

impl TransferModalState {
    pub fn new(window: &mut Window, cx: &mut Context<FerrumDbApp>) -> Self {
        let source_query_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("SELECT * FROM tabela_origem")
        });
        let target_table_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("tabela_destino")
        });
        Self {
            open: false,
            source_query_input,
            target_connection_id: None,
            target_table_input,
            mode: TransferMode::CreateAndInsert,
            use_transaction: true,
            columns: Vec::new(),
            preview_sql: None,
            error: None,
            report: None,
        }
    }
}

pub fn render_transfer_modal(
    state: &TransferModalState,
    connections: &[(ConnectionId, String, String)],
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let locale = crate::app::current_locale(cx);
    let bg = theme.background;
    let border_color = theme.border;
    let subtle = theme.secondary;
    let muted = theme.muted_foreground;

    div()
        .id("transfer-modal-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x00000088))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_transfer_modal(cx);
        }))
        .child(
            div()
                .id("transfer-modal-card")
                .w(px(760.))
                .max_w(px(840.))
                .max_h(px(660.))
                .bg(bg)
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
                                .child(Icon::new(IconName::Database).size_4())
                                .child(
                                    div()
                                        .text_base()
                                        .font_semibold()
                                        .child(ferrumdb_core::t(locale, "transfer.title")),
                                ),
                        )
                        .child(
                            Button::new("tr-close")
                                .ghost()
                                .xsmall()
                                .label("×")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_transfer_modal(cx);
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(div().text_xs().font_semibold().child(ferrumdb_core::t(locale, "transfer.source")))
                        .child(Input::new(&state.source_query_input).xsmall()),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_xs().font_semibold().child(ferrumdb_core::t(locale, "transfer.target_conn")))
                        .child(
                            div().flex().flex_wrap().gap_1().children(
                                connections.iter().enumerate().map(|(i, (id, name, drv))| {
                                    let active = state.target_connection_id == Some(*id);
                                    let target_id = *id;
                                    let btn = Button::new(("tr-target-conn", i))
                                        .xsmall()
                                        .label(format!("{name} ({drv})"));
                                    if active { btn.primary() } else { btn.outline() }.on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            this.transfer_modal.target_connection_id = Some(target_id);
                                            this.transfer_modal.preview_sql = None;
                                            cx.notify();
                                        }),
                                    )
                                }),
                            ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(div().text_xs().font_semibold().child(ferrumdb_core::t(locale, "transfer.target_table")))
                                .child(Input::new(&state.target_table_input).xsmall()),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(div().text_xs().font_semibold().child(ferrumdb_core::t(locale, "transfer.mode")))
                                .child(
                                    div().flex().flex_wrap().gap_1().children(
                                        TransferMode::ALL.iter().enumerate().map(|(i, mode)| {
                                            let m = *mode;
                                            let active = state.mode == m;
                                            let btn = Button::new(("tr-mode", i))
                                                .xsmall()
                                                .label(m.label());
                                            if active { btn.primary() } else { btn.outline() }
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.transfer_modal.mode = m;
                                                    this.transfer_modal.preview_sql = None;
                                                    cx.notify();
                                                }))
                                        }),
                                    ),
                                ),
                        ),
                )
                .child(
                    div()
                        .id("tr-columns-box")
                        .max_h(px(160.))
                        .overflow_y_scroll()
                        .p_2()
                        .rounded_md()
                        .bg(subtle)
                        .border_1()
                        .border_color(border_color)
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .child(format!("Mapeamento de colunas ({})", state.columns.len())),
                        )
                        .children(state.columns.iter().enumerate().map(|(idx, col)| {
                            let inc_btn = Button::new(("tr-col-inc", idx))
                                .xsmall()
                                .label(if col.include { "✓" } else { "—" });
                            let inc_btn = if col.include {
                                inc_btn.primary()
                            } else {
                                inc_btn.outline()
                            }
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(c) = this.transfer_modal.columns.get_mut(idx) {
                                    c.include = !c.include;
                                    this.transfer_modal.preview_sql = None;
                                    cx.notify();
                                }
                            }));

                            let key_btn = Button::new(("tr-col-key", idx))
                                .xsmall()
                                .label(if col.is_key { "PK" } else { "Col" });
                            let key_btn = if col.is_key {
                                key_btn.primary()
                            } else {
                                key_btn.outline()
                            }
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(c) = this.transfer_modal.columns.get_mut(idx) {
                                    c.is_key = !c.is_key;
                                    this.transfer_modal.preview_sql = None;
                                    cx.notify();
                                }
                            }));

                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .text_xs()
                                .child(inc_btn)
                                .child(key_btn)
                                .child(div().flex_1().child(format!(
                                    "{} → {} ({})",
                                    col.source_name, col.target_name, col.target_type
                                )))
                        })),
                )
                .when_some(state.preview_sql.clone(), |card, sql| {
                    card.child(
                        div()
                            .id("tr-preview-sql")
                            .max_h(px(110.))
                            .overflow_y_scroll()
                            .p_2()
                            .rounded_md()
                            .bg(subtle)
                            .border_1()
                            .border_color(border_color)
                            .font_family("monospace")
                            .text_xs()
                            .child(sql),
                    )
                })
                .when_some(state.error.clone(), |card, err| {
                    card.child(div().text_xs().text_color(theme.danger).child(err))
                })
                .when_some(state.report.clone(), |card, rep| {
                    let color = if rep.error_rows > 0 || rep.cancelled {
                        theme.warning
                    } else {
                        theme.success
                    };
                    let detail = rep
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
                                "transfer.report",
                                &[
                                    ("transferred", &rep.transferred_rows.to_string()),
                                    ("total", &rep.total_rows.to_string()),
                                    ("ms", &rep.elapsed_ms.to_string()),
                                    ("errors", &rep.error_rows.to_string()),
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
                            div()
                                .flex_1()
                                .text_xs()
                                .text_color(muted)
                                .child(ferrumdb_core::t(locale, "transfer.streaming")),
                        )
                        .child(
                            Button::new("tr-tx-toggle")
                                .outline()
                                .small()
                                .label(if state.use_transaction {
                                    ferrumdb_core::t(locale, "transfer.tx_on")
                                } else {
                                    ferrumdb_core::t(locale, "transfer.tx_off")
                                })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.transfer_modal.use_transaction =
                                        !this.transfer_modal.use_transaction;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("tr-preview")
                                .outline()
                                .small()
                                .label(ferrumdb_core::t(locale, "transfer.preview_sql"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.preview_transfer_modal(cx);
                                })),
                        )
                        .child(
                            Button::new("tr-cancel")
                                .outline()
                                .small()
                                .label(ferrumdb_core::t(locale, "common.close"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_transfer_modal(cx);
                                })),
                        )
                        .child(
                            Button::new("tr-execute")
                                .primary()
                                .small()
                                .label(ferrumdb_core::t(locale, "transfer.run"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.execute_transfer_modal(cx);
                                })),
                        ),
                ),
        )
}
