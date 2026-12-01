use crate::app::FerrumDbApp;
use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Icon, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PreferencesSection {
    #[default]
    General,
    SqlEditor,
    Results,
    Safety,
    Drivers,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PreferenceValues {
    max_rows: usize,
    editor_font_size: usize,
    grid_font_size: usize,
    default_auto_commit: bool,
    confirm_prod_sql: bool,
    confirm_prod_data: bool,
    disable_edit_if_key_missing: bool,
    use_all_columns_as_key: bool,
    confirm_before_save: bool,
    refresh_after_update: bool,
    automatic_row_count: bool,
    show_errors_in_dialog: bool,
}

impl PreferenceValues {
    fn defaults(max_rows: usize) -> Self {
        Self {
            max_rows,
            editor_font_size: 13,
            grid_font_size: 12,
            default_auto_commit: true,
            confirm_prod_sql: true,
            confirm_prod_data: true,
            disable_edit_if_key_missing: false,
            use_all_columns_as_key: true,
            confirm_before_save: false,
            refresh_after_update: true,
            automatic_row_count: true,
            show_errors_in_dialog: false,
        }
    }

    fn from_json(raw: &str, defaults: Self) -> Option<Self> {
        let value: serde_json::Value = serde_json::from_str(raw).ok()?;
        let number = |key: &str, fallback: usize, min: usize, max: usize| {
            value.get(key).and_then(serde_json::Value::as_u64)
                .and_then(|n| usize::try_from(n).ok())
                .filter(|n| (*n >= min) && (*n <= max))
                .unwrap_or(fallback)
        };
        let flag = |key: &str, fallback: bool| {
            value.get(key).and_then(serde_json::Value::as_bool).unwrap_or(fallback)
        };
        Some(Self {
            max_rows: number("max_rows", defaults.max_rows, 1, 1_000_000),
            editor_font_size: number("editor_font_size", defaults.editor_font_size, 10, 22),
            grid_font_size: number("grid_font_size", defaults.grid_font_size, 10, 20),
            default_auto_commit: flag("default_auto_commit", defaults.default_auto_commit),
            confirm_prod_sql: flag("confirm_prod_sql", defaults.confirm_prod_sql),
            confirm_prod_data: flag("confirm_prod_data", defaults.confirm_prod_data),
            disable_edit_if_key_missing: flag(
                "disable_edit_if_key_missing",
                defaults.disable_edit_if_key_missing,
            ),
            use_all_columns_as_key: flag(
                "use_all_columns_as_key",
                defaults.use_all_columns_as_key,
            ),
            confirm_before_save: flag("confirm_before_save", defaults.confirm_before_save),
            refresh_after_update: flag("refresh_after_update", defaults.refresh_after_update),
            automatic_row_count: flag("automatic_row_count", defaults.automatic_row_count),
            show_errors_in_dialog: flag("show_errors_in_dialog", defaults.show_errors_in_dialog),
        })
    }
}

#[derive(Debug, Clone, Copy)]
struct PreferenceSnapshot {
    editor_font_size: usize,
    grid_font_size: usize,
    default_auto_commit: bool,
    confirm_prod_sql: bool,
    confirm_prod_data: bool,
    disable_edit_if_key_missing: bool,
    use_all_columns_as_key: bool,
    confirm_before_save: bool,
    refresh_after_update: bool,
    automatic_row_count: bool,
    show_errors_in_dialog: bool,
}

/// Global Workbench preferences modal state (`Janela -> Preferências...`).
pub struct PreferencesState {
    pub open: bool,
    pub section: PreferencesSection,
    pub save_error: Option<String>,
    pub max_rows_input: Entity<InputState>,
    pub editor_font_size: usize,
    pub grid_font_size: usize,
    pub default_auto_commit: bool,
    pub confirm_prod_sql: bool,
    pub confirm_prod_data: bool,
    pub disable_edit_if_key_missing: bool,
    pub use_all_columns_as_key: bool,
    pub confirm_before_save: bool,
    pub refresh_after_update: bool,
    pub automatic_row_count: bool,
    pub show_errors_in_dialog: bool,
    snapshot: Option<PreferenceSnapshot>,
}

impl PreferencesState {
    pub fn new(max_rows: usize, window: &mut Window, cx: &mut Context<FerrumDbApp>) -> Self {
        let defaults = PreferenceValues::defaults(max_rows);
        let values = std::fs::read_to_string(
            ferrumdb_core::default_config_dir().join("preferences.json"),
        )
        .ok()
        .and_then(|raw| PreferenceValues::from_json(&raw, defaults))
        .unwrap_or(defaults);
        let max_rows_input = cx.new(|cx| {
            let mut st = InputState::new(window, cx).placeholder("1000");
            st.set_value(values.max_rows.to_string(), window, cx);
            st
        });
        Self {
            open: false,
            section: PreferencesSection::General,
            save_error: None,
            max_rows_input,
            editor_font_size: values.editor_font_size,
            grid_font_size: values.grid_font_size,
            default_auto_commit: values.default_auto_commit,
            confirm_prod_sql: values.confirm_prod_sql,
            confirm_prod_data: values.confirm_prod_data,
            disable_edit_if_key_missing: values.disable_edit_if_key_missing,
            use_all_columns_as_key: values.use_all_columns_as_key,
            confirm_before_save: values.confirm_before_save,
            refresh_after_update: values.refresh_after_update,
            automatic_row_count: values.automatic_row_count,
            show_errors_in_dialog: values.show_errors_in_dialog,
            snapshot: None,
        }
    }

    pub fn loaded_max_rows(&self, cx: &App) -> usize {
        self.max_rows_input.read(cx).value().parse().unwrap_or(1000)
    }

    pub fn begin_edit(&mut self) {
        self.section = PreferencesSection::General;
        self.save_error = None;
        self.snapshot = Some(PreferenceSnapshot {
            editor_font_size: self.editor_font_size,
            grid_font_size: self.grid_font_size,
            default_auto_commit: self.default_auto_commit,
            confirm_prod_sql: self.confirm_prod_sql,
            confirm_prod_data: self.confirm_prod_data,
            disable_edit_if_key_missing: self.disable_edit_if_key_missing,
            use_all_columns_as_key: self.use_all_columns_as_key,
            confirm_before_save: self.confirm_before_save,
            refresh_after_update: self.refresh_after_update,
            automatic_row_count: self.automatic_row_count,
            show_errors_in_dialog: self.show_errors_in_dialog,
        });
        self.open = true;
    }

    pub fn cancel_edit(&mut self) {
        self.save_error = None;
        if let Some(saved) = self.snapshot.take() {
            self.editor_font_size = saved.editor_font_size;
            self.grid_font_size = saved.grid_font_size;
            self.default_auto_commit = saved.default_auto_commit;
            self.confirm_prod_sql = saved.confirm_prod_sql;
            self.confirm_prod_data = saved.confirm_prod_data;
            self.disable_edit_if_key_missing = saved.disable_edit_if_key_missing;
            self.use_all_columns_as_key = saved.use_all_columns_as_key;
            self.confirm_before_save = saved.confirm_before_save;
            self.refresh_after_update = saved.refresh_after_update;
            self.automatic_row_count = saved.automatic_row_count;
            self.show_errors_in_dialog = saved.show_errors_in_dialog;
        }
        self.open = false;
    }

    pub fn finish_edit(&mut self) {
        self.save_error = None;
        self.snapshot = None;
        self.open = false;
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
    let section = state.section;

    let section_buttons: Vec<_> = [
        ("prefs-general", "Geral", PreferencesSection::General),
        ("prefs-editor", "Editor SQL", PreferencesSection::SqlEditor),
        ("prefs-results", "Resultados", PreferencesSection::Results),
        ("prefs-safety", "Segurança", PreferencesSection::Safety),
        ("prefs-drivers", "Drivers", PreferencesSection::Drivers),
    ]
    .into_iter()
    .map(|(id, label, target)| {
        let button = Button::new(id).xsmall().label(label).on_click(cx.listener(
            move |this, _, _, cx| {
                this.preferences.section = target;
                cx.notify();
            },
        ));
        if section == target { button.primary() } else { button.outline() }
    })
    .collect();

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
                .w(px(650.))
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
                    div().flex().flex_wrap().gap_1().children(section_buttons),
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
                        .when(section == PreferencesSection::Results, |content| content.child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(div().text_xs().child("Limite padrão de linhas (max_rows)"))
                                .child(div().w(px(120.)).child(Input::new(&state.max_rows_input).xsmall())),
                        ))
                        .when(section == PreferencesSection::SqlEditor, |content| content.child(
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
                        ))
                        .when(section == PreferencesSection::Results, |content| content.child(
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
                        ))
                        .when(section == PreferencesSection::Results, |content| {
                            content
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_xs().child("Desabilitar edição se não houver chave primária"))
                                        .child(
                                            toggle_btn(
                                                "pref-rs-disable-no-key",
                                                state.disable_edit_if_key_missing,
                                                "✓ Sim",
                                                "Não",
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.preferences.disable_edit_if_key_missing =
                                                    !this.preferences.disable_edit_if_key_missing;
                                                cx.notify();
                                            })),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_xs().child("Usar todas as colunas como chave ao salvar (sem PK)"))
                                        .child(
                                            toggle_btn(
                                                "pref-rs-use-all-cols",
                                                state.use_all_columns_as_key,
                                                "✓ Sim",
                                                "Não",
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.preferences.use_all_columns_as_key =
                                                    !this.preferences.use_all_columns_as_key;
                                                cx.notify();
                                            })),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_xs().child("Confirmar e revisar SQL antes de salvar alterações"))
                                        .child(
                                            toggle_btn(
                                                "pref-rs-confirm-save",
                                                state.confirm_before_save,
                                                "✓ Sim",
                                                "Não",
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.preferences.confirm_before_save =
                                                    !this.preferences.confirm_before_save;
                                                cx.notify();
                                            })),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_xs().child("Recarregar grid após atualizar"))
                                        .child(
                                            toggle_btn(
                                                "pref-rs-refresh-after",
                                                state.refresh_after_update,
                                                "✓ Sim",
                                                "Não",
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.preferences.refresh_after_update =
                                                    !this.preferences.refresh_after_update;
                                                cx.notify();
                                            })),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_xs().child("Contagem automática de linhas (SELECT COUNT)"))
                                        .child(
                                            toggle_btn(
                                                "pref-rs-auto-count",
                                                state.automatic_row_count,
                                                "✓ Sim",
                                                "Não",
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.preferences.automatic_row_count =
                                                    !this.preferences.automatic_row_count;
                                                cx.notify();
                                            })),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_xs().child("Exibir erros de gravação em uma janela"))
                                        .child(
                                            toggle_btn(
                                                "pref-rs-error-dialog",
                                                state.show_errors_in_dialog,
                                                "✓ Sim",
                                                "Não",
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.preferences.show_errors_in_dialog =
                                                    !this.preferences.show_errors_in_dialog;
                                                cx.notify();
                                            })),
                                        ),
                                )
                        })
                        .when(section == PreferencesSection::General, |content| content.child(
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
                        ))
                        .when(section == PreferencesSection::Safety, |content| content.child(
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
                        ))
                        .when(section == PreferencesSection::Safety, |content| content.child(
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
                        ))
                        .when(section == PreferencesSection::Drivers, |content| {
                            let cap_rows = ferrumdb_core::DriverKind::CONNECTABLE.iter().map(|drv| {
                                let caps = drv.capabilities();
                                let yes_no = |label: &str, ok: bool| {
                                    if ok { format!("✓ {label}") } else { format!("— {label}") }
                                };
                                let summary = [
                                    yes_no("Schemas", caps.supports_schemas),
                                    yes_no("DDL", caps.supports_ddl),
                                    yes_no("Paginação", caps.supports_pagination),
                                    yes_no("Cancelar", caps.supports_cancel),
                                    yes_no("Transações", caps.supports_transactions),
                                    yes_no("Edição", caps.supports_grid_edit),
                                    yes_no("SSL", caps.supports_ssl),
                                    yes_no("SSH", caps.supports_ssh),
                                    yes_no("Sessões", caps.supports_sessions_view),
                                ]
                                .join(" · ");
                                div()
                                    .p_2()
                                    .rounded_sm()
                                    .border_1()
                                    .border_color(border_color)
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_semibold()
                                            .child(format!("{} ({})", drv.display_name(), drv.id())),
                                    )
                                    .child(div().text_xs().text_color(theme.muted_foreground).child(summary))
                            });
                            let planned = ferrumdb_core::DriverKind::PLANNED
                                .iter()
                                .map(|d| d.display_name())
                                .collect::<Vec<_>>()
                                .join(", ");
                            content.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(div().text_sm().font_semibold().child("Drivers conectáveis e capacidades"))
                                    .children(cap_rows)
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child(format!("Previstos no enum (não conectáveis ainda): {planned}.")),
                                    ),
                            )
                        }),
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
                        .when_some(state.save_error.clone(), |footer, error| {
                            footer.child(div().flex_1().text_xs().text_color(theme.danger).child(error))
                        })
                        .child(
                            Button::new("prefs-defaults")
                                .outline()
                                .small()
                                .label("Restaurar padrões")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.restore_preferences_defaults(window, cx);
                                })),
                        )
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

#[cfg(test)]
mod tests {
    use super::PreferenceValues;

    #[test]
    fn loads_saved_preferences_and_ignores_invalid_fields() {
        let defaults = PreferenceValues::defaults(1000);
        let values = PreferenceValues::from_json(
            r#"{"max_rows":500,"editor_font_size":18,"grid_font_size":999,"default_auto_commit":false,"confirm_prod_sql":false}"#,
            defaults,
        )
        .unwrap();
        assert_eq!(values.max_rows, 500);
        assert_eq!(values.editor_font_size, 18);
        assert_eq!(values.grid_font_size, defaults.grid_font_size);
        assert!(!values.default_auto_commit);
        assert!(!values.confirm_prod_sql);
        assert_eq!(values.confirm_prod_data, defaults.confirm_prod_data);
        assert!(PreferenceValues::from_json("broken", defaults).is_none());
    }
}
