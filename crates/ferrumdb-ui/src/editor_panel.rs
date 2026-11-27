use crate::app::FerrumDbApp;
use crate::tabs::{QueryTab, render_tabs_bar};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::*;

/// Renders the SQL Editor pane with tabs on top and a DBeaver-style vertical
/// action strip on the left side of the editor.
pub fn render_editor_panel(
    tabs: &[QueryTab],
    active_tab: usize,
    active_editor: &Entity<EditorState>,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let border_color = theme.border;
    let sidebar_bg = theme.sidebar;
    let tabs_bar = render_tabs_bar(tabs, active_tab, cx);
    let editor_entity = active_editor.clone();

    div()
        .flex()
        .flex_col()
        .size_full()
        .child(tabs_bar)
        .child(
            div()
                .flex()
                .flex_1()
                .h_full()
                .overflow_hidden()
                .child(
                    // DBeaver-style vertical SQL Editor action strip
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_1()
                        .p_1p5()
                        .border_r_1()
                        .border_color(border_color)
                        .bg(sidebar_bg)
                        .child(
                            Button::new("run-sql")
                                .label("▶")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.run_sql(window, cx);
                                })),
                        )
                        .child(
                            Button::new("explain-sql")
                                .label("Plan")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.explain_active_sql(cx);
                                })),
                        )
                        .child(
                            Button::new("format-sql")
                                .label("Fmt")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.format_active_sql(window, cx);
                                })),
                        )
                        .child(
                            Button::new("import-csv")
                                .label("CSV")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.import_csv_from_clipboard(window, cx);
                                })),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .h_full()
                        .overflow_hidden()
                        .p_2()
                        .child(Editor::new(&editor_entity).h(relative(1.))),
                ),
        )
}
