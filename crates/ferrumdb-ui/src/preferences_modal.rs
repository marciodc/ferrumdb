use crate::app::FerrumDbApp;
use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Icon, StyledExt as _};
use gpui_kit::*;

/// Global Workbench preferences modal state (`Janela -> Preferências...`).
pub struct PreferencesState {
    pub open: bool,
    pub max_rows_input: Entity<InputState>,
    pub editor_font_size: usize,
    pub grid_font_size: usize,
    pub default_auto_commit: bool,
    pub confirm_prod_sql: bool,
    pub confirm_prod_data: bool,
}

impl PreferencesState {
    pub fn new(max_rows: usize, window: &mut Window, cx: &mut Context<FerrumDbApp>) -> Self {
        let max_rows_input = cx.new(|cx| {
            let mut st = InputState::new(window, cx).placeholder("1000");
            st.set_value(max_rows.to_string(), window, cx);
            st
        });
        Self {
            open: false,
            max_rows_input,
            editor_font_size: 13,
            grid_font_size: 12,
            default_auto_commit: true,
            confirm_prod_sql: true,
            confirm_prod_data: true,
        }
    }
}

pub fn render_preferences_modal(
    state: &PreferencesState,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let bg = theme.background;
    let border_color = theme.border;
    let subtle = theme.secondary;

    let toggle_btn = |id: &'static str, active: bool, label_on: &'static str, label_off: &'static str| {
        let b = Button::new(id).xsmall().label(if active { label_on } else { label_off });
        if active { b.primary() } else { b.outline() }
    };

    div()
        .id("prefs-modal-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x00000088))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_preferences_modal(cx);
        }))
        .child(
            div()
                .id("prefs-modal-card")
                .w(px(520.))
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
                                .child(Icon::new(IconName::Settings).size_4())
                                .child(div().text_base().font_semibold().child("Preferências")),
                        )
                        .child(
                            Button::new("prefs-close")
                                .ghost()
                                .xsmall()
                                .label("×")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_preferences_modal(cx);
                                })),
                        ),
                )
                .child(
                    div()
                        .p_3()
                        .rounded_md()
                        .bg(subtle)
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
                                .child(div().text_xs().child("Limite padrão de linhas (max_rows)"))
                                .child(div().w(px(120.)).child(Input::new(&state.max_rows_input).xsmall())),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(div().text_xs().child("Tamanho da fonte do Editor SQL"))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .child(
                                            Button::new("pref-ed-font-minus")
                                                .outline()
                                                .xsmall()
                                                .label("-")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.preferences.editor_font_size =
                                                        this.preferences.editor_font_size.saturating_sub(1).max(10);
                                                    cx.notify();
                                                })),
                                        )
                                        .child(div().text_xs().px_2().child(format!("{} px", state.editor_font_size)))
                                        .child(
                                            Button::new("pref-ed-font-plus")
                                                .outline()
                                                .xsmall()
                                                .label("+")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.preferences.editor_font_size =
                                                        (this.preferences.editor_font_size + 1).min(22);
                                                    cx.notify();
                                                })),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(div().text_xs().child("Tamanho da fonte do Grid"))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .child(
                                            Button::new("pref-grid-font-minus")
                                                .outline()
                                                .xsmall()
                                                .label("-")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.preferences.grid_font_size =
                                                        this.preferences.grid_font_size.saturating_sub(1).max(10);
                                                    cx.notify();
                                                })),
                                        )
                                        .child(div().text_xs().px_2().child(format!("{} px", state.grid_font_size)))
                                        .child(
                                            Button::new("pref-grid-font-plus")
                                                .outline()
                                                .xsmall()
                                                .label("+")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.preferences.grid_font_size =
                                                        (this.preferences.grid_font_size + 1).min(20);
                                                    cx.notify();
                                                })),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(div().text_xs().child("Auto-commit padrão em novas conexões"))
                                .child(
                                    toggle_btn("pref-autocommit", state.default_auto_commit, "✓ Ativado", "Manual")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.preferences.default_auto_commit =
                                                !this.preferences.default_auto_commit;
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(div().text_xs().child("Confirmar SQL em Produção"))
                                .child(
                                    toggle_btn("pref-confirm-sql", state.confirm_prod_sql, "✓ Sim", "Não")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.preferences.confirm_prod_sql =
                                                !this.preferences.confirm_prod_sql;
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(div().text_xs().child("Confirmar alterações de dados em Produção"))
                                .child(
                                    toggle_btn("pref-confirm-data", state.confirm_prod_data, "✓ Sim", "Não")
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.preferences.confirm_prod_data =
                                                !this.preferences.confirm_prod_data;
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
                        .pt_2()
                        .border_t_1()
                        .border_color(border_color)
                        .child(
                            Button::new("prefs-cancel")
                                .outline()
                                .small()
                                .label("Cancelar")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_preferences_modal(cx);
                                })),
                        )
                        .child(
                            Button::new("prefs-save")
                                .primary()
                                .small()
                                .label("Aplicar e Salvar")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.save_preferences_modal(window, cx);
                                })),
                        ),
                ),
        )
}
