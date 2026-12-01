use crate::app::FerrumDbApp;
use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::scroll::ScrollableElement as _;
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
    let sidebar_bg = theme.sidebar;
    let border_color = theme.border;
    let hover_bg = theme.accent;
    let fg = theme.foreground;
    let muted = theme.muted_foreground;
    let primary = theme.primary;
    let primary_fg = theme.primary_foreground;
    let section = state.section;

    let search_q = state.search_input.read(cx).value().trim().to_ascii_lowercase();
    let categories: &[(&str, &str, PreferencesSection, bool, &str)] = &[
        ("prefs-general", "Geral", PreferencesSection::General, false, "geral idioma auto-commit timeout desempenho"),
        ("prefs-results", "Editor de Dados", PreferencesSection::Results, true, "editor dados resultados grid csv delimitador linhas pk undo fetch"),
        ("prefs-editor", "Editor SQL", PreferencesSection::SqlEditor, true, "editor sql fonte"),
        ("prefs-safety", "Segurança", PreferencesSection::Safety, false, "segurança producao confirmar"),
        ("prefs-shortcuts", "Atalhos", PreferencesSection::Shortcuts, false, "atalhos teclado ctrl alt"),
        ("prefs-drivers", "Drivers", PreferencesSection::Drivers, false, "drivers postgres mysql sqlite"),
    ];
    let matches_filter = |label: &str, target: PreferencesSection, keywords: &str| {
        search_q.is_empty()
            || section == target
            || label.to_ascii_lowercase().contains(&search_q)
            || keywords.contains(&search_q)
    };
    let show_editors_group = categories
        .iter()
        .any(|(_, label, target, under_editors, kw)| *under_editors && matches_filter(label, *target, kw));

    let nav_item = |id: &'static str, label: &'static str, target: PreferencesSection, indented: bool| {
        let active = section == target;
        div()
            .id(id)
            .relative()
            .flex()
            .items_center()
            .gap_1p5()
            .px_2p5()
            .py_1()
            .when(indented, |el| el.pl_5())
            .text_xs()
            .rounded_sm()
            .cursor_pointer()
            .bg(if active { bg } else { sidebar_bg })
            .when(active, |el| {
                el.font_semibold().text_color(fg).border_l_2().border_color(primary)
            })
            .when(!active, |el| el.text_color(muted))
            .hover(move |s| s.bg(hover_bg))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.preferences.section = target;
                cx.notify();
            }))
            .child(label)
    };

    let mut sidebar_items: Vec<AnyElement> = Vec::new();
    for (id, label, target, under_editors, kw) in categories {
        if !under_editors && matches_filter(label, *target, kw) {
            if *target == PreferencesSection::General {
                sidebar_items.push(nav_item(id, label, *target, false).into_any_element());
                if show_editors_group {
                    sidebar_items.push(
                        div()
                            .px_2p5()
                            .pt_2()
                            .pb_0p5()
                            .text_xs()
                            .font_semibold()
                            .text_color(muted)
                            .child("Editores")
                            .into_any_element(),
                    );
                    for (eid, elabel, etarget, eunder, ekw) in categories {
                        if *eunder && matches_filter(elabel, *etarget, ekw) {
                            sidebar_items.push(nav_item(eid, elabel, *etarget, true).into_any_element());
                        }
                    }
                }
            } else {
                sidebar_items.push(nav_item(id, label, *target, false).into_any_element());
            }
        }
    }

    let section_title = match section {
        PreferencesSection::General => "Geral",
        PreferencesSection::Results => "Editor de Dados",
        PreferencesSection::SqlEditor => "Editor SQL",
        PreferencesSection::Safety => "Segurança",
        PreferencesSection::Shortcuts => "Atalhos de Teclado",
        PreferencesSection::Drivers => "Drivers e Capacidades",
    };

    let toggle_btn = |id: &'static str, active: bool, label_on: &'static str, label_off: &'static str| {
        let b = Button::new(id).xsmall().label(if active { label_on } else { label_off });
        if active { b.primary() } else { b.outline() }
    };

    let check_row = |id: &'static str, checked: bool, label: &'static str| {
        div()
            .id(id)
            .flex()
            .items_center()
            .gap_2()
            .py_0p5()
            .cursor_pointer()
            .hover(move |s| s.text_color(fg))
            .child(
                div()
                    .w(px(14.))
                    .h(px(14.))
                    .flex_shrink_0()
                    .rounded(px(3.))
                    .border_1()
                    .border_color(if checked { primary } else { border_color })
                    .bg(if checked { primary } else { bg })
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(checked, |el| {
                        el.child(Icon::new(IconName::Check).size(px(10.)).text_color(primary_fg))
                    }),
            )
            .child(div().text_xs().child(label))
    };

    let group_header = |title: &'static str| {
        div()
            .text_xs()
            .font_semibold()
            .text_color(fg)
            .pb_1()
            .border_b_1()
            .border_color(border_color)
            .child(title)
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
                .w(px(860.))
                .h(px(620.))
                .bg(bg)
                .border_1()
                .border_color(border_color)
                .rounded_lg()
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
                        .px_4()
                        .py_2p5()
                        .border_b_1()
                        .border_color(border_color)
                        .bg(sidebar_bg)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(Icon::new(IconName::Settings).size_4())
                                .child(div().text_sm().font_semibold().child("Preferências")),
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
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .overflow_hidden()
                        .child(
                            div()
                                .w(px(210.))
                                .h_full()
                                .flex_shrink_0()
                                .bg(sidebar_bg)
                                .border_r_1()
                                .border_color(border_color)
                                .p_2()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(Input::new(&state.search_input).small())
                                .child(
                                    div()
                                        .flex_1()
                                        .min_h_0()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .overflow_y_scrollbar()
                                        .children(sidebar_items),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .min_h_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .px_4()
                                        .py_2p5()
                                        .border_b_1()
                                        .border_color(border_color)
                                        .text_sm()
                                        .font_semibold()
                                        .child(section_title),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_y_scrollbar()
                                        .p_4()
                                        .flex()
                                        .flex_col()
                                        .gap_3()
                                        .when(section == PreferencesSection::Results, |content| {
                                            content.child(
                                                div()
                                                    .flex()
                                                    .gap_6()
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .flex()
                                                            .flex_col()
                                                            .gap_3()
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .flex_col()
                                                                    .gap_1p5()
                                                                    .child(group_header("Consultas"))
                                                                    .child(
                                                                        div()
                                                                            .flex()
                                                                            .items_center()
                                                                            .justify_between()
                                                                            .gap_2()
                                                                            .child(div().text_xs().child("Tamanho de resultados recuperados"))
                                                                            .child(div().w(px(88.)).child(Input::new(&state.max_rows_input).xsmall())),
                                                                    )
                                                                    .child(
                                                                        check_row(
                                                                            "pref-rs-autofetch",
                                                                            state.auto_fetch_next_segment,
                                                                            "Recuperar o próximo segmento automaticamente",
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.auto_fetch_next_segment = !this.preferences.auto_fetch_next_segment;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        check_row(
                                                                            "pref-rs-reread",
                                                                            state.reread_on_scrolling,
                                                                            "Atualizar dados ao ler a próxima página",
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.reread_on_scrolling = !this.preferences.reread_on_scrolling;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        check_row(
                                                                            "pref-rs-max-sql",
                                                                            state.max_rows_use_sql,
                                                                            "Usar SQL (LIMIT) para limitar tamanho de busca",
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.max_rows_use_sql = !this.preferences.max_rows_use_sql;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .flex()
                                                                            .items_center()
                                                                            .justify_between()
                                                                            .gap_2()
                                                                            .child(div().text_xs().child("Modo de ordenação de resultados"))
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
                                                                            .gap_2()
                                                                            .child(div().text_xs().child("Ordenação padrão"))
                                                                            .child(
                                                                                toggle_btn("pref-rs-order-asc", state.ordering_policy_default_asc, "ASC", "DESC")
                                                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                                                        this.preferences.ordering_policy_default_asc = !this.preferences.ordering_policy_default_asc;
                                                                                        cx.notify();
                                                                                    })),
                                                                            ),
                                                                    ),
                                                            )
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .flex_col()
                                                                    .gap_1p5()
                                                                    .child(group_header("Ação no caso de chave faltante"))
                                                                    .child(
                                                                        check_row(
                                                                            "pref-rs-use-all-cols",
                                                                            state.use_all_columns_as_key,
                                                                            "Usar todas as colunas como chave ao salvar",
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.use_all_columns_as_key = !this.preferences.use_all_columns_as_key;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        check_row(
                                                                            "pref-rs-disable-no-key",
                                                                            state.disable_edit_if_key_missing,
                                                                            "Desabilitar edição de dados",
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.disable_edit_if_key_missing = !this.preferences.disable_edit_if_key_missing;
                                                                            cx.notify();
                                                                        })),
                                                                    ),
                                                            )
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .flex_col()
                                                                    .gap_1p5()
                                                                    .child(group_header("Histórico"))
                                                                    .child(
                                                                        div()
                                                                            .flex()
                                                                            .items_center()
                                                                            .justify_between()
                                                                            .gap_2()
                                                                            .child(div().text_xs().child("Tamanho do histórico de desfazer (0 = desativado)"))
                                                                            .child(
                                                                                div()
                                                                                    .flex()
                                                                                    .items_center()
                                                                                    .gap_1()
                                                                                    .child(
                                                                                        Button::new("pref-undo-minus")
                                                                                            .outline()
                                                                                            .xsmall()
                                                                                            .label("-")
                                                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                                                this.preferences.edit_undo_level =
                                                                                                    this.preferences.edit_undo_level.saturating_sub(50);
                                                                                                cx.notify();
                                                                                            })),
                                                                                    )
                                                                                    .child(div().w_10().text_center().text_xs().child(format!("{}", state.edit_undo_level)))
                                                                                    .child(
                                                                                        Button::new("pref-undo-plus")
                                                                                            .outline()
                                                                                            .xsmall()
                                                                                            .label("+")
                                                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                                                this.preferences.edit_undo_level =
                                                                                                    (this.preferences.edit_undo_level + 50).min(1000);
                                                                                                cx.notify();
                                                                                            })),
                                                                                    ),
                                                                            ),
                                                                    ),
                                                            )
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .flex_col()
                                                                    .gap_1p5()
                                                                    .child(group_header("Avançado"))
                                                                    .child(
                                                                        div()
                                                                            .flex()
                                                                            .items_center()
                                                                            .justify_between()
                                                                            .gap_2()
                                                                            .child(div().text_xs().child("Timeout para cancelamento de consulta (s)"))
                                                                            .child(
                                                                                div()
                                                                                    .flex()
                                                                                    .items_center()
                                                                                    .gap_1()
                                                                                    .child(
                                                                                        Button::new("pref-rs-timeout-dec")
                                                                                            .outline()
                                                                                            .xsmall()
                                                                                            .label("-")
                                                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                                                this.preferences.cancel_timeout_secs =
                                                                                                    this.preferences.cancel_timeout_secs.saturating_sub(5).max(5);
                                                                                                cx.notify();
                                                                                            })),
                                                                                    )
                                                                                    .child(div().w_10().text_center().text_xs().child(format!("{}s", state.cancel_timeout_secs)))
                                                                                    .child(
                                                                                        Button::new("pref-rs-timeout-inc")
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
                                                                    .child(
                                                                        check_row(
                                                                            "pref-rs-subselect",
                                                                            state.force_subselect_for_filters,
                                                                            "Sempre usar sub-select para filtros",
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.force_subselect_for_filters = !this.preferences.force_subselect_for_filters;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        check_row(
                                                                            "pref-rs-ignore-lbl",
                                                                            state.ignore_column_label,
                                                                            "Usar nomes de colunas em vez de rótulos",
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.ignore_column_label = !this.preferences.ignore_column_label;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        check_row(
                                                                            "pref-rs-fetch-size",
                                                                            state.use_fetch_size,
                                                                            "Usar tamanho de busca (fetch size)",
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.use_fetch_size = !this.preferences.use_fetch_size;
                                                                            cx.notify();
                                                                        })),
                                                                    ),
                                                            ),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w_0()
                                                            .flex()
                                                            .flex_col()
                                                            .gap_3()
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .flex_col()
                                                                    .gap_1p5()
                                                                    .child(group_header("Diversos"))
                                                                    .child(
                                                                        check_row(
                                                                            "pref-rs-keep-open",
                                                                            state.keep_statement_open,
                                                                            "Manter cursores abertos no editor SQL",
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.keep_statement_open = !this.preferences.keep_statement_open;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        check_row(
                                                                            "pref-rs-insert-after",
                                                                            state.insert_new_rows_after_current,
                                                                            "Inserir novas linhas após a atual",
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.insert_new_rows_after_current = !this.preferences.insert_new_rows_after_current;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        check_row(
                                                                            "pref-rs-refresh-after",
                                                                            state.refresh_after_update,
                                                                            "Recarregar após atualizar",
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.refresh_after_update = !this.preferences.refresh_after_update;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        check_row(
                                                                            "pref-rs-nav-filters",
                                                                            state.use_navigator_filters,
                                                                            "Usar filtros do navegador",
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.use_navigator_filters = !this.preferences.use_navigator_filters;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        check_row(
                                                                            "pref-rs-dt-editor",
                                                                            state.use_datetime_editor,
                                                                            "Ativar editor de data/hora avançado",
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.use_datetime_editor = !this.preferences.use_datetime_editor;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        check_row(
                                                                            "pref-rs-auto-count",
                                                                            state.automatic_row_count,
                                                                            "Contagem de linhas automática",
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.automatic_row_count = !this.preferences.automatic_row_count;
                                                                            cx.notify();
                                                                        })),
                                                                    ),
                                                            )
                                                            .child(
                                                                div()
                                                                    .flex()
                                                                    .flex_col()
                                                                    .gap_1p5()
                                                                    .child(group_header("UI"))
                                                                    .child(
                                                                        check_row(
                                                                            "pref-rs-confirm-save",
                                                                            state.confirm_before_save,
                                                                            "Mostrar confirmação antes de salvar",
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.confirm_before_save = !this.preferences.confirm_before_save;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        check_row(
                                                                            "pref-rs-error-dialog",
                                                                            state.show_errors_in_dialog,
                                                                            "Exibir erros em uma janela",
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.show_errors_in_dialog = !this.preferences.show_errors_in_dialog;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        check_row(
                                                                            "pref-rs-mark-occ",
                                                                            state.mark_cell_value_occurrences,
                                                                            "Marcar ocorrências do valor da célula selecionada",
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.mark_cell_value_occurrences = !this.preferences.mark_cell_value_occurrences;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        check_row(
                                                                            "pref-rs-img-browser",
                                                                            state.image_browser_renderer,
                                                                            "Exibir imagens no navegador de internet",
                                                                        )
                                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                                            this.preferences.image_browser_renderer = !this.preferences.image_browser_renderer;
                                                                            cx.notify();
                                                                        })),
                                                                    )
                                                                    .child(
                                                                        div()
                                                                            .flex()
                                                                            .items_center()
                                                                            .justify_between()
                                                                            .gap_2()
                                                                            .pt_1()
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
                                                                                    .child(div().w_12().text_center().text_xs().child(format!("{} px", state.grid_font_size)))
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
                                                                    ),
                                                            ),
                                                    ),
                                            )
                                        })
                                        .when(section == PreferencesSection::SqlEditor, |content| {
                                            content
                                                .child(group_header("Aparência e Fonte"))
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
                                                                .child(div().w_12().text_center().text_xs().child(format!("{} px", state.editor_font_size)))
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
                                        })
                                        .when(section == PreferencesSection::General, |content| {
                                            content
                                                .child(group_header("Conexões e Formatos"))
                                                .child(
                                                    check_row(
                                                        "pref-autocommit",
                                                        state.default_auto_commit,
                                                        "Auto-commit padrão em novas conexões",
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.default_auto_commit = !this.preferences.default_auto_commit;
                                                        cx.notify();
                                                    })),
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
                                                                    this.preferences.csv_delimiter_comma = !this.preferences.csv_delimiter_comma;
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
                                                                        .label("-")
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
                                                .child(div().pt_2().child(group_header("Interface e Idioma")))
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
                                        })
                                        .when(section == PreferencesSection::Safety, |content| {
                                            content
                                                .child(group_header("Proteção em Produção"))
                                                .child(
                                                    check_row(
                                                        "pref-confirm-sql",
                                                        state.confirm_prod_sql,
                                                        "Confirmar execução de SQL em conexões de Produção",
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.confirm_prod_sql = !this.preferences.confirm_prod_sql;
                                                        cx.notify();
                                                    })),
                                                )
                                                .child(
                                                    check_row(
                                                        "pref-confirm-data",
                                                        state.confirm_prod_data,
                                                        "Confirmar alterações de dados em conexões de Produção",
                                                    )
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.preferences.confirm_prod_data = !this.preferences.confirm_prod_data;
                                                        cx.notify();
                                                    })),
                                                )
                                        })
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
                                                    .p_2p5()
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
                                                    .child(div().text_xs().text_color(muted).child(summary))
                                            });
                                            let planned = ferrumdb_core::DriverKind::PLANNED
                                                .iter()
                                                .map(|d| d.display_name())
                                                .collect::<Vec<_>>()
                                                .join(", ");
                                            content
                                                .child(group_header("Drivers Conectáveis e Capacidades"))
                                                .children(cap_rows)
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(muted)
                                                        .child(format!("Previstos no enum (não conectáveis ainda): {planned}.")),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(muted)
                                                        .child(format!(
                                                            "Módulos opcionais P3: {}.",
                                                            ferrumdb_core::OPTIONAL_P3_MODULES
                                                                .iter()
                                                                .map(|m| m.name)
                                                                .collect::<Vec<_>>()
                                                                .join(", ")
                                                        )),
                                                )
                                        })
                                        .when(section == PreferencesSection::Shortcuts, |content| {
                                            content
                                                .child(group_header("Atalhos de Teclado Personalizáveis"))
                                                .children(state.shortcut_inputs.iter().map(|(_key, label, inp)| {
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .gap_2()
                                                        .child(div().text_xs().child(*label))
                                                        .child(div().w(px(160.)).child(Input::new(inp).small()))
                                                }))
                                        }),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .px_4()
                        .py_2p5()
                        .border_t_1()
                        .border_color(border_color)
                        .bg(sidebar_bg)
                        .when_some(state.save_error.clone(), |footer, error| {
                            footer.child(div().flex_1().text_xs().text_color(theme.danger).child(error))
                        })
                        .child(
                            Button::new("prefs-defaults")
                                .outline()
                                .small()
                                .label("Restaurar Padrões")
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
                                .label("Aplicar e Fechar")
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
