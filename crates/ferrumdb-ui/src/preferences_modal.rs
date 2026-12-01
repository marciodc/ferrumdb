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
    Shortcuts,
    Drivers,
    Migration,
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
    csv_delimiter_comma: bool,
    cancel_timeout_secs: usize,
    locale: ferrumdb_core::UiLocale,
    max_rows_use_sql: bool,
    auto_fetch_next_segment: bool,
    reread_on_scrolling: bool,
    ordering_strategy_server: bool,
    force_subselect_for_filters: bool,
    insert_new_rows_after_current: bool,
    mark_cell_value_occurrences: bool,
    edit_undo_level: usize,
    ordering_policy_default_asc: bool,
    ignore_column_label: bool,
    use_fetch_size: bool,
    keep_statement_open: bool,
    use_navigator_filters: bool,
    use_datetime_editor: bool,
    image_browser_renderer: bool,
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
            csv_delimiter_comma: true,
            cancel_timeout_secs: 30,
            locale: ferrumdb_core::UiLocale::PtBr,
            max_rows_use_sql: true,
            auto_fetch_next_segment: false,
            reread_on_scrolling: false,
            ordering_strategy_server: true,
            force_subselect_for_filters: false,
            insert_new_rows_after_current: false,
            mark_cell_value_occurrences: true,
            edit_undo_level: 50,
            ordering_policy_default_asc: true,
            ignore_column_label: false,
            use_fetch_size: true,
            keep_statement_open: false,
            use_navigator_filters: false,
            use_datetime_editor: true,
            image_browser_renderer: false,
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
            csv_delimiter_comma: flag("csv_delimiter_comma", defaults.csv_delimiter_comma),
            cancel_timeout_secs: number("cancel_timeout_secs", defaults.cancel_timeout_secs, 1, 3600),
            locale: value
                .get("locale")
                .and_then(serde_json::Value::as_str)
                .map(ferrumdb_core::UiLocale::from_code)
                .unwrap_or(defaults.locale),
            max_rows_use_sql: flag("max_rows_use_sql", defaults.max_rows_use_sql),
            auto_fetch_next_segment: flag("auto_fetch_next_segment", defaults.auto_fetch_next_segment),
            reread_on_scrolling: flag("reread_on_scrolling", defaults.reread_on_scrolling),
            ordering_strategy_server: flag("ordering_strategy_server", defaults.ordering_strategy_server),
            force_subselect_for_filters: flag("force_subselect_for_filters", defaults.force_subselect_for_filters),
            insert_new_rows_after_current: flag("insert_new_rows_after_current", defaults.insert_new_rows_after_current),
            mark_cell_value_occurrences: flag("mark_cell_value_occurrences", defaults.mark_cell_value_occurrences),
            edit_undo_level: number("edit_undo_level", defaults.edit_undo_level, 1, 500),
            ordering_policy_default_asc: flag("ordering_policy_default_asc", defaults.ordering_policy_default_asc),
            ignore_column_label: flag("ignore_column_label", defaults.ignore_column_label),
            use_fetch_size: flag("use_fetch_size", defaults.use_fetch_size),
            keep_statement_open: flag("keep_statement_open", defaults.keep_statement_open),
            use_navigator_filters: flag("use_navigator_filters", defaults.use_navigator_filters),
            use_datetime_editor: flag("use_datetime_editor", defaults.use_datetime_editor),
            image_browser_renderer: flag("image_browser_renderer", defaults.image_browser_renderer),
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
    csv_delimiter_comma: bool,
    cancel_timeout_secs: usize,
    locale: ferrumdb_core::UiLocale,
    max_rows_use_sql: bool,
    auto_fetch_next_segment: bool,
    reread_on_scrolling: bool,
    ordering_strategy_server: bool,
    force_subselect_for_filters: bool,
    insert_new_rows_after_current: bool,
    mark_cell_value_occurrences: bool,
    edit_undo_level: usize,
    ordering_policy_default_asc: bool,
    ignore_column_label: bool,
    use_fetch_size: bool,
    keep_statement_open: bool,
    use_navigator_filters: bool,
    use_datetime_editor: bool,
    image_browser_renderer: bool,
}

/// Global Workbench preferences modal state (`Janela -> Preferências...`).
pub struct PreferencesState {
    pub open: bool,
    pub section: PreferencesSection,
    pub save_error: Option<String>,
    pub search_input: Entity<InputState>,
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
    pub csv_delimiter_comma: bool,
    pub cancel_timeout_secs: usize,
    pub locale: ferrumdb_core::UiLocale,
    pub max_rows_use_sql: bool,
    pub auto_fetch_next_segment: bool,
    pub reread_on_scrolling: bool,
    pub ordering_strategy_server: bool,
    pub force_subselect_for_filters: bool,
    pub insert_new_rows_after_current: bool,
    pub mark_cell_value_occurrences: bool,
    pub edit_undo_level: usize,
    pub ordering_policy_default_asc: bool,
    pub ignore_column_label: bool,
    pub use_fetch_size: bool,
    pub keep_statement_open: bool,
    pub use_navigator_filters: bool,
    pub use_datetime_editor: bool,
    pub image_browser_renderer: bool,
    pub shortcut_inputs: Vec<(String, &'static str, Entity<InputState>)>,
    pub dbeaver_path_input: Entity<InputState>,
    pub dbeaver_policy: ferrumdb_core::DbeaverConflictPolicy,
    pub dbeaver_preview: Option<ferrumdb_core::DbeaverMigrationPreview>,
    pub dbeaver_report: Option<ferrumdb_core::DbeaverMigrationReport>,
    pub dbeaver_error: Option<String>,
    snapshot: Option<PreferenceSnapshot>,
}

impl PreferencesState {
    pub fn new(max_rows: usize, window: &mut Window, cx: &mut Context<FerrumDbApp>) -> Self {
        let defaults = PreferenceValues::defaults(max_rows);
        let raw_prefs = std::fs::read_to_string(
            ferrumdb_core::default_config_dir().join("preferences.json"),
        )
        .ok();
        let values = raw_prefs
            .as_deref()
            .and_then(|raw| PreferenceValues::from_json(raw, defaults))
            .unwrap_or(defaults);
        let saved_shortcuts: serde_json::Value = raw_prefs
            .as_deref()
            .and_then(|raw| serde_json::from_str(raw).ok())
            .and_then(|v: serde_json::Value| v.get("shortcuts").cloned())
            .unwrap_or(serde_json::Value::Null);
        let search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Pesquisar preferências..."));
        let max_rows_input = cx.new(|cx| {
            let mut st = InputState::new(window, cx).placeholder("1000");
            st.set_value(values.max_rows.to_string(), window, cx);
            st
        });
        let shortcut_defs = [
            ("execute_sql", "Executar instrução SQL", "Ctrl+Enter"),
            ("execute_script", "Executar script completo", "Alt+X"),
            ("format_sql", "Formatar SQL", "Ctrl+Shift+F"),
            ("quick_search", "Busca rápida de objetos", "Ctrl+K"),
            ("history", "Histórico / Query Manager", "Ctrl+H"),
            ("snippets", "Snippets / Bookmarks", "Ctrl+B"),
        ];
        let shortcut_inputs = shortcut_defs
            .into_iter()
            .map(|(key, label, def_val)| {
                let val = saved_shortcuts
                    .get(key)
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or(def_val)
                    .to_string();
                let inp = cx.new(|cx| {
                    let mut st = InputState::new(window, cx).placeholder(def_val);
                    st.set_value(val, window, cx);
                    st
                });
                (key.to_string(), label, inp)
            })
            .collect();
        let default_db_dir = ferrumdb_core::default_dbeaver_workspace_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let dbeaver_path_input = cx.new(|cx| {
            let mut st = InputState::new(window, cx)
                .placeholder("/caminho/para/DBeaverData/workspace6");
            if !default_db_dir.is_empty() {
                st.set_value(default_db_dir, window, cx);
            }
            st
        });
        Self {
            open: false,
            section: PreferencesSection::General,
            save_error: None,
            search_input,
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
            csv_delimiter_comma: values.csv_delimiter_comma,
            cancel_timeout_secs: values.cancel_timeout_secs,
            locale: values.locale,
            max_rows_use_sql: values.max_rows_use_sql,
            auto_fetch_next_segment: values.auto_fetch_next_segment,
            reread_on_scrolling: values.reread_on_scrolling,
            ordering_strategy_server: values.ordering_strategy_server,
            force_subselect_for_filters: values.force_subselect_for_filters,
            insert_new_rows_after_current: values.insert_new_rows_after_current,
            mark_cell_value_occurrences: values.mark_cell_value_occurrences,
            edit_undo_level: values.edit_undo_level,
            ordering_policy_default_asc: values.ordering_policy_default_asc,
            ignore_column_label: values.ignore_column_label,
            use_fetch_size: values.use_fetch_size,
            keep_statement_open: values.keep_statement_open,
            use_navigator_filters: values.use_navigator_filters,
            use_datetime_editor: values.use_datetime_editor,
            image_browser_renderer: values.image_browser_renderer,
            shortcut_inputs,
            dbeaver_path_input,
            dbeaver_policy: ferrumdb_core::DbeaverConflictPolicy::SkipExisting,
            dbeaver_preview: None,
            dbeaver_report: None,
            dbeaver_error: None,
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
            csv_delimiter_comma: self.csv_delimiter_comma,
            cancel_timeout_secs: self.cancel_timeout_secs,
            locale: self.locale,
            max_rows_use_sql: self.max_rows_use_sql,
            auto_fetch_next_segment: self.auto_fetch_next_segment,
            reread_on_scrolling: self.reread_on_scrolling,
            ordering_strategy_server: self.ordering_strategy_server,
            force_subselect_for_filters: self.force_subselect_for_filters,
            insert_new_rows_after_current: self.insert_new_rows_after_current,
            mark_cell_value_occurrences: self.mark_cell_value_occurrences,
            edit_undo_level: self.edit_undo_level,
            ordering_policy_default_asc: self.ordering_policy_default_asc,
            ignore_column_label: self.ignore_column_label,
            use_fetch_size: self.use_fetch_size,
            keep_statement_open: self.keep_statement_open,
            use_navigator_filters: self.use_navigator_filters,
            use_datetime_editor: self.use_datetime_editor,
            image_browser_renderer: self.image_browser_renderer,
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
            self.csv_delimiter_comma = saved.csv_delimiter_comma;
            self.cancel_timeout_secs = saved.cancel_timeout_secs;
            self.locale = saved.locale;
            self.max_rows_use_sql = saved.max_rows_use_sql;
            self.auto_fetch_next_segment = saved.auto_fetch_next_segment;
            self.reread_on_scrolling = saved.reread_on_scrolling;
            self.ordering_strategy_server = saved.ordering_strategy_server;
            self.force_subselect_for_filters = saved.force_subselect_for_filters;
            self.insert_new_rows_after_current = saved.insert_new_rows_after_current;
            self.mark_cell_value_occurrences = saved.mark_cell_value_occurrences;
            self.edit_undo_level = saved.edit_undo_level;
            self.ordering_policy_default_asc = saved.ordering_policy_default_asc;
            self.ignore_column_label = saved.ignore_column_label;
            self.use_fetch_size = saved.use_fetch_size;
            self.keep_statement_open = saved.keep_statement_open;
            self.use_navigator_filters = saved.use_navigator_filters;
            self.use_datetime_editor = saved.use_datetime_editor;
            self.image_browser_renderer = saved.image_browser_renderer;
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

    let search_q = state.search_input.read(cx).value().trim().to_ascii_lowercase();
    let section_buttons: Vec<_> = [
        ("prefs-general", "Geral", PreferencesSection::General, "geral auto-commit timeout desempenho"),
        ("prefs-editor", "Editor SQL", PreferencesSection::SqlEditor, "editor sql fonte"),
        ("prefs-results", "Resultados", PreferencesSection::Results, "resultados grid csv delimitador linhas pk"),
        ("prefs-safety", "Segurança", PreferencesSection::Safety, "segurança producao confirmar"),
        ("prefs-shortcuts", "Atalhos", PreferencesSection::Shortcuts, "atalhos teclado ctrl alt"),
        ("prefs-drivers", "Drivers", PreferencesSection::Drivers, "drivers postgres mysql sqlite"),
        ("prefs-migration", "Migração DBeaver", PreferencesSection::Migration, "dbeaver importar migrar workspace"),
    ]
    .into_iter()
    .filter(|(_, label, target, keywords)| {
        search_q.is_empty()
            || section == *target
            || label.to_ascii_lowercase().contains(&search_q)
            || keywords.contains(&search_q)
    })
    .map(|(id, label, target, _)| {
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
                    div().w_full().child(Input::new(&state.search_input).small()),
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
                                        .child(div().text_xs().child("Usar SQL (LIMIT) para limitar resultados"))
                                        .child(
                                            toggle_btn("pref-rs-max-sql", state.max_rows_use_sql, "✓ Sim", "Não")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.preferences.max_rows_use_sql = !this.preferences.max_rows_use_sql;
                                                    cx.notify();
                                                })),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_xs().child("Recuperar próximo segmento automaticamente"))
                                        .child(
                                            toggle_btn("pref-rs-autofetch", state.auto_fetch_next_segment, "✓ Sim", "Não")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.preferences.auto_fetch_next_segment = !this.preferences.auto_fetch_next_segment;
                                                    cx.notify();
                                                })),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_xs().child("Atualizar dados ao ler próxima página"))
                                        .child(
                                            toggle_btn("pref-rs-reread", state.reread_on_scrolling, "✓ Sim", "Não")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.preferences.reread_on_scrolling = !this.preferences.reread_on_scrolling;
                                                    cx.notify();
                                                })),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_xs().child("Estratégia de ordenação (Servidor vs Local)"))
                                        .child(
                                            toggle_btn("pref-rs-order-srv", state.ordering_strategy_server, "Servidor", "Local")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.preferences.ordering_strategy_server = !this.preferences.ordering_strategy_server;
                                                    cx.notify();
                                                })),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_xs().child("Sempre usar subselect para filtros SQL"))
                                        .child(
                                            toggle_btn("pref-rs-subselect", state.force_subselect_for_filters, "✓ Sim", "Não")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.preferences.force_subselect_for_filters = !this.preferences.force_subselect_for_filters;
                                                    cx.notify();
                                                })),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_xs().child("Inserir novas linhas após a linha atual"))
                                        .child(
                                            toggle_btn("pref-rs-insert-after", state.insert_new_rows_after_current, "✓ Sim", "Final")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.preferences.insert_new_rows_after_current = !this.preferences.insert_new_rows_after_current;
                                                    cx.notify();
                                                })),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_xs().child("Marcar ocorrências do valor da célula selecionada"))
                                        .child(
                                            toggle_btn("pref-rs-mark-occ", state.mark_cell_value_occurrences, "✓ Sim", "Não")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.preferences.mark_cell_value_occurrences = !this.preferences.mark_cell_value_occurrences;
                                                    cx.notify();
                                                })),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_xs().child("Ordenação padrão (ASC vs DESC)"))
                                        .child(
                                            toggle_btn("pref-rs-order-asc", state.ordering_policy_default_asc, "ASC", "DESC")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.preferences.ordering_policy_default_asc = !this.preferences.ordering_policy_default_asc;
                                                    cx.notify();
                                                })),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_xs().child("Usar nomes físicos de colunas em vez de rótulos"))
                                        .child(
                                            toggle_btn("pref-rs-ignore-lbl", state.ignore_column_label, "✓ Sim", "Não")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.preferences.ignore_column_label = !this.preferences.ignore_column_label;
                                                    cx.notify();
                                                })),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_xs().child("Usar fetch size em lotes"))
                                        .child(
                                            toggle_btn("pref-rs-fetch-size", state.use_fetch_size, "✓ Sim", "Não")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.preferences.use_fetch_size = !this.preferences.use_fetch_size;
                                                    cx.notify();
                                                })),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_xs().child("Manter cursores abertos no editor SQL"))
                                        .child(
                                            toggle_btn("pref-rs-keep-open", state.keep_statement_open, "✓ Sim", "Não")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.preferences.keep_statement_open = !this.preferences.keep_statement_open;
                                                    cx.notify();
                                                })),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_xs().child("Usar filtros do navegador na grade"))
                                        .child(
                                            toggle_btn("pref-rs-nav-filters", state.use_navigator_filters, "✓ Sim", "Não")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.preferences.use_navigator_filters = !this.preferences.use_navigator_filters;
                                                    cx.notify();
                                                })),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_xs().child("Editor de Data/Hora avançado"))
                                        .child(
                                            toggle_btn("pref-rs-dt-editor", state.use_datetime_editor, "✓ Sim", "Não")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.preferences.use_datetime_editor = !this.preferences.use_datetime_editor;
                                                    cx.notify();
                                                })),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_xs().child("Exibir imagens no navegador"))
                                        .child(
                                            toggle_btn("pref-rs-img-browser", state.image_browser_renderer, "✓ Sim", "Não")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.preferences.image_browser_renderer = !this.preferences.image_browser_renderer;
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
                        .when(section == PreferencesSection::General, |content| {
                            content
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
                                        .child(div().text_xs().child("Delimitador padrão de CSV (Formatos)"))
                                        .child(
                                            toggle_btn("pref-csv-delim", state.csv_delimiter_comma, "Vírgula (,)", "Ponto e vírgula (;)")
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.preferences.csv_delimiter_comma =
                                                        !this.preferences.csv_delimiter_comma;
                                                    cx.notify();
                                                })),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_xs().child("Idioma da interface (i18n)"))
                                        .child(
                                            toggle_btn(
                                                "pref-ui-locale",
                                                state.locale == ferrumdb_core::UiLocale::PtBr,
                                                "Português (BR)",
                                                "English (US)",
                                            )
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.preferences.locale =
                                                    if this.preferences.locale == ferrumdb_core::UiLocale::PtBr {
                                                        ferrumdb_core::UiLocale::EnUs
                                                    } else {
                                                        ferrumdb_core::UiLocale::PtBr
                                                    };
                                                cx.notify();
                                            })),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_xs().child("Timeout de cancelamento de consulta (s)"))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_1()
                                                .child(
                                                    Button::new("pref-timeout-dec")
                                                        .outline()
                                                        .xsmall()
                                                        .label("−")
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.preferences.cancel_timeout_secs =
                                                                this.preferences.cancel_timeout_secs.saturating_sub(5).max(5);
                                                            cx.notify();
                                                        })),
                                                )
                                                .child(div().w_12().text_center().text_xs().child(format!("{}s", state.cancel_timeout_secs)))
                                                .child(
                                                    Button::new("pref-timeout-inc")
                                                        .outline()
                                                        .xsmall()
                                                        .label("+")
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.preferences.cancel_timeout_secs =
                                                                (this.preferences.cancel_timeout_secs + 5).min(600);
                                                            cx.notify();
                                                        })),
                                                ),
                                        ),
                                )
                        })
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
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child(format!(
                                                "Módulos opcionais P3 (adiados sob demanda): {}.",
                                                ferrumdb_core::OPTIONAL_P3_MODULES
                                                    .iter()
                                                    .map(|m| m.name)
                                                    .collect::<Vec<_>>()
                                                    .join(", ")
                                            )),
                                    ),
                            )
                        })
                        .when(section == PreferencesSection::Shortcuts, |content| {
                            content.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(div().text_sm().font_semibold().child("Atalhos de teclado personalizáveis"))
                                    .children(state.shortcut_inputs.iter().map(|(_key, label, inp)| {
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_2()
                                            .child(div().text_xs().child(*label))
                                            .child(div().w(px(160.)).child(Input::new(inp).small()))
                                    })),
                            )
                        })
                        .when(section == PreferencesSection::Migration, |content| {
                            let policy = state.dbeaver_policy;
                            content.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(div().text_sm().font_semibold().child("Importar Workspace do DBeaver"))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.muted_foreground)
                                            .child("Importa conexões (data-sources.json), projetos e scripts SQL com preview e resolução de conflitos. Senhas criptografadas não são migradas automaticamente."),
                                    )
                                    .child(div().w_full().child(Input::new(&state.dbeaver_path_input).small()))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_1()
                                            .child(div().text_xs().child("Conflitos:"))
                                            .children([
                                                ("mig-pol-skip", "Pular", ferrumdb_core::DbeaverConflictPolicy::SkipExisting),
                                                ("mig-pol-over", "Sobrescrever", ferrumdb_core::DbeaverConflictPolicy::OverwriteExisting),
                                                ("mig-pol-ren", "Renomear", ferrumdb_core::DbeaverConflictPolicy::RenameNew),
                                            ].into_iter().map(|(id, label, p)| {
                                                let b = Button::new(id).xsmall().label(label).on_click(cx.listener(move |this, _, _, cx| {
                                                    this.preferences.dbeaver_policy = p;
                                                    cx.notify();
                                                }));
                                                if policy == p { b.primary() } else { b.outline() }
                                            }))
                                            .child(
                                                Button::new("mig-preview-btn")
                                                    .outline()
                                                    .xsmall()
                                                    .label("Analisar")
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preview_dbeaver_migration_action(cx);
                                                    })),
                                            )
                                            .when(state.dbeaver_preview.is_some(), |el| {
                                                el.child(
                                                    Button::new("mig-apply-btn")
                                                        .primary()
                                                        .xsmall()
                                                        .label("Importar Agora")
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.apply_dbeaver_migration_action(cx);
                                                        })),
                                                )
                                            }),
                                    )
                                    .when_some(state.dbeaver_error.as_ref(), |el, err| {
                                        el.child(div().text_xs().text_color(theme.danger).child(err.clone()))
                                    })
                                    .when_some(state.dbeaver_preview.as_ref(), |el, prev| {
                                        let conflicts = prev.connections.iter().filter(|c| c.has_conflict).count();
                                        el.child(
                                            div()
                                                .p_2()
                                                .rounded_sm()
                                                .border_1()
                                                .border_color(border_color)
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .text_xs()
                                                .child(format!(
                                                    "Preview: {} projeto(s) • {} conexão(ões) ({conflicts} conflito(s)) • {} script(s) SQL",
                                                    prev.projects.len(),
                                                    prev.connections.len(),
                                                    prev.scripts.len()
                                                ))
                                                .children(prev.warnings.iter().take(4).map(|w| {
                                                    div().text_color(theme.muted_foreground).child(format!("⚠ {w}"))
                                                })),
                                        )
                                    })
                                    .when_some(state.dbeaver_report.as_ref(), |el, rep| {
                                        el.child(
                                            div()
                                                .p_2()
                                                .rounded_sm()
                                                .border_1()
                                                .border_color(border_color)
                                                .flex()
                                                .flex_col()
                                                .gap_1()
                                                .text_xs()
                                                .child(div().font_semibold().child("Relatório de Migração"))
                                                .child(format!(
                                                    "Importadas: {} | Sobrescritas: {} | Renomeadas: {} | Ignoradas: {} | Projetos: {} | Scripts: {}",
                                                    rep.imported_connections,
                                                    rep.overwritten_connections,
                                                    rep.renamed_connections,
                                                    rep.skipped_connections,
                                                    rep.imported_projects,
                                                    rep.imported_scripts
                                                )),
                                        )
                                    }),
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
