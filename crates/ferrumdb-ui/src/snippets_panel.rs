use crate::app::FerrumDbApp;
use ferrumdb_core::SqlSnippet;
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Icon;
use gpui_kit::component::StyledExt as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::*;

/// Renders the collapsible SQL Snippets / Bookmarks panel.
pub fn render_snippets_panel(
    snippets: &[SqlSnippet],
    snippets_filter: &Entity<InputState>,
    filter_text: &str,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let locale = cx.entity().read(cx).preferences.locale;
    let border_color = theme.border;
    let muted = theme.muted_foreground;
    let bg_sidebar = theme.sidebar;
    let hover_bg = theme.accent;
    let filter_lower = filter_text.trim().to_lowercase();

    let items: Vec<_> = snippets
        .iter()
        .enumerate()
        .filter(|(_, snip)| {
            filter_lower.is_empty()
                || snip.title.to_lowercase().contains(&filter_lower)
                || snip.sql.to_lowercase().contains(&filter_lower)
        })
        .map(|(idx, snip)| {
            let snip_id = snip.id;
            let sql_to_load = snip.sql.clone();
            let preview: String = snip
                .sql
                .lines()
                .next()
                .unwrap_or("")
                .chars()
                .take(56)
                .collect();

            div()
                .id(("snippet-item", idx))
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .px_2()
                .py_1()
                .rounded_sm()
                .cursor_pointer()
                .hover(move |s| s.bg(hover_bg))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.load_sql_into_active_tab(sql_to_load.clone(), window, cx);
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .overflow_hidden()
                        .child(div().text_xs().font_semibold().child(snip.title.clone()))
                        .child(div().text_xs().text_color(muted).truncate().child(preview)),
                )
                .child(
                    div()
                        .id(("del-snippet", idx))
                        .px_1()
                        .text_xs()
                        .text_color(muted)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.delete_snippet(snip_id, cx);
                        }))
                        .child(Icon::new(IconName::Trash)),
                )
        })
        .collect();

    div()
        .flex()
        .flex_col()
        .h_40()
        .border_t_1()
        .border_color(border_color)
        .bg(bg_sidebar)
        .p_2()
        .gap_1()
        .overflow_hidden()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child(ferrumdb_core::tf(locale, "snippets.header", &[("count", &snippets.len().to_string())])),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().w(px(200.)).child(Input::new(snippets_filter)))
                        .child(
                            Button::new("save-snippet-panel")
                                .icon(IconName::Bookmark)
                                .label(ferrumdb_core::t(locale, "snippets.save_sql"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.save_active_sql_as_snippet(cx);
                                })),
                        ),
                ),
        )
        .child(
            div()
                .id("snippets-scroll")
                .flex_1()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_0p5()
                .children(items),
        )
}
