use crate::app::FerrumDbApp;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::input::EditorState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Represents an open SQL query tab in the workbench.
pub struct QueryTab {
    pub title: String,
    pub editor: Entity<EditorState>,
}

/// Renders the SQL editor tab bar with "+ Nova Aba" and tab close controls.
pub fn render_tabs_bar(
    tabs: &[QueryTab],
    active_ix: usize,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let border_color = theme.border;
    let active_bg = theme.background;
    let inactive_bg = theme.sidebar;
    let muted = theme.muted_foreground;
    let hover_bg = theme.accent;
    let show_close = tabs.len() > 1;

    let tab_buttons = tabs.iter().enumerate().map(|(idx, tab)| {
        let is_active = idx == active_ix;
        let title = tab.title.clone();

        div()
            .id(("sql-tab", idx))
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .py_1()
            .border_r_1()
            .border_color(border_color)
            .cursor_pointer()
            .bg(if is_active { active_bg } else { inactive_bg })
            .hover(move |s| s.bg(hover_bg))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.select_tab(idx, cx);
            }))
            .child(div().text_sm().child(title))
            .when(show_close, |el| {
                el.child(
                    div()
                        .id(("close-tab", idx))
                        .text_xs()
                        .text_color(muted)
                        .px_1()
                        .rounded_sm()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.close_tab(idx, cx);
                        }))
                        .child("×"),
                )
            })
    });

    div()
        .flex()
        .items_center()
        .border_b_1()
        .border_color(border_color)
        .bg(inactive_bg)
        .children(tab_buttons)
        .child(
            div()
                .id("new-sql-tab")
                .px_3()
                .py_1()
                .text_sm()
                .text_color(muted)
                .cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.new_tab(window, cx);
                }))
                .child("+ Nova Aba"),
        )
}
