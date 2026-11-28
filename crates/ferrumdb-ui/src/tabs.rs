use crate::app::FerrumDbApp;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::EditorState;
use gpui_kit::component::{ActiveTheme as _, Icon, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Kind of open workbench tab (SQL script or opened table/view).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TabKind {
    Script,
    Table { table_name: String, query: String },
}

/// Represents an open workbench tab (SQL script or table) in DBeaver style.
pub struct QueryTab {
    pub title: String,
    pub kind: TabKind,
    pub editor: Option<Entity<EditorState>>,
}

impl QueryTab {
    pub fn script(title: impl Into<String>, editor: Entity<EditorState>) -> Self {
        Self {
            title: title.into(),
            kind: TabKind::Script,
            editor: Some(editor),
        }
    }

    pub fn table(table_name: String, query: String) -> Self {
        Self {
            title: table_name.clone(),
            kind: TabKind::Table { table_name, query },
            editor: None,
        }
    }

    pub fn is_script(&self) -> bool {
        matches!(self.kind, TabKind::Script)
    }
}

/// Renders the unified DBeaver-style workbench tab bar for SQL scripts and opened tables.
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
        let icon = if tab.is_script() {
            IconName::FileText
        } else {
            IconName::Table
        };

        div()
            .id(("sql-tab", idx))
            .flex()
            .items_center()
            .gap_1p5()
            .px_3()
            .py_1()
            .border_r_1()
            .border_color(border_color)
            .cursor_pointer()
            .bg(if is_active { active_bg } else { inactive_bg })
            .when(is_active, |el| el.font_semibold())
            .hover(move |s| s.bg(hover_bg))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.select_tab(idx, window, cx);
            }))
            .child(Icon::new(icon).size_3p5().text_color(muted))
            .child(div().text_sm().child(title))
            .when(show_close, |el| {
                el.child(
                    div()
                        .id(("close-tab", idx))
                        .text_xs()
                        .text_color(muted)
                        .px_1()
                        .rounded_sm()
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.close_tab(idx, window, cx);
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
