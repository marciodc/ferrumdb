use crate::app::{BottomViewMode, FerrumDbApp};
use crate::structure_panel::TableStructure;
use ferrumdb_core::{ConnectionId, ResultSet};
use gpui_kit::assets::IconName;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{EditorState, Input, InputState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Icon, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Per-tab snapshot for an opened table/view so switching tabs preserves state.
#[derive(Clone)]
pub struct TableTabSnapshot {
    pub result: ResultSet,
    pub structure: Option<TableStructure>,
    pub bottom_view: BottomViewMode,
    pub filter_text: String,
    pub filter_sql_active: bool,
    pub offset: usize,
    pub order_by: Option<(String, bool)>,
}

/// Per-tab snapshot for a SQL script tab so switching scripts preserves results.
#[derive(Clone, Default)]
pub struct ScriptTabSnapshot {
    pub result_sets: Vec<(String, ResultSet)>,
    pub active_result_tab: usize,
    pub output_log: Vec<String>,
    pub results_visible: bool,
}

/// Kind of open workbench tab (SQL script or opened table/view).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TabKind {
    Script,
    Table { table_name: String, query: String },
    View { mode: BottomViewMode },
}

/// Represents an open workbench tab (SQL script or table) in DBeaver style.
pub struct QueryTab {
    pub title: String,
    pub kind: TabKind,
    pub pinned: bool,
    pub project: Option<String>,
    pub connection_id: Option<ConnectionId>,
    pub schema_name: Option<String>,
    pub editor: Option<Entity<EditorState>>,
    pub table_state: Option<TableTabSnapshot>,
    pub script_state: Option<ScriptTabSnapshot>,
}

impl QueryTab {
    pub fn script(
        title: impl Into<String>,
        editor: Entity<EditorState>,
        project: Option<String>,
    ) -> Self {
        Self {
            title: title.into(),
            kind: TabKind::Script,
            pinned: false,
            project,
            connection_id: None,
            schema_name: None,
            editor: Some(editor),
            table_state: None,
            script_state: Some(ScriptTabSnapshot::default()),
        }
    }

    pub fn table(table_name: String, query: String) -> Self {
        Self {
            title: table_name.clone(),
            kind: TabKind::Table { table_name, query },
            pinned: false,
            project: None,
            connection_id: None,
            schema_name: None,
            editor: None,
            table_state: None,
            script_state: None,
        }
    }

    pub fn view(title: impl Into<String>, mode: BottomViewMode) -> Self {
        Self {
            title: title.into(),
            kind: TabKind::View { mode },
            pinned: false,
            project: None,
            connection_id: None,
            schema_name: None,
            editor: None,
            table_state: None,
            script_state: None,
        }
    }

    pub fn is_script(&self) -> bool {
        matches!(self.kind, TabKind::Script)
    }

    pub fn project_name(&self) -> &str {
        self.project
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("General")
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
    let fg = theme.foreground;
    let muted = theme.muted_foreground;
    let hover_bg = theme.accent;
    let show_close = true;

    let app_entity = cx.entity().clone();
    let locale = app_entity.read(cx).preferences.locale;
    let tab_buttons = tabs.iter().enumerate().map(|(idx, tab)| {
        let is_active = idx == active_ix;
        let is_script = tab.is_script();
        let is_pinned = tab.pinned;
        let title = tab.title.clone();
        let icon = match &tab.kind {
            TabKind::Script => IconName::FileText,
            TabKind::Table { .. } => IconName::Table,
            TabKind::View { mode } => match mode {
                BottomViewMode::Erd | BottomViewMode::Compare => IconName::GitBranch,
                BottomViewMode::ErrorLog => IconName::ShieldAlert,
                BottomViewMode::ExecutionLog => IconName::Clock,
                BottomViewMode::SearchResults => IconName::Search,
                BottomViewMode::Sessions | BottomViewMode::Tasks => IconName::List,
                _ => IconName::Table,
            },
        };
        let menu_app = app_entity.clone();

        div()
            .id(("sql-tab", idx))
            .relative()
            .flex()
            .items_center()
            .gap_1p5()
            .px_3()
            .py_1()
            .border_r_1()
            .border_color(border_color)
            .when(is_active, |el| {
                el.font_semibold().text_color(fg).child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .h(px(2.))
                        .bg(rgb(0x2563eb)),
                )
            })
            .when(!is_active, |el| el.text_color(muted))
            .cursor_pointer()
            .bg(if is_active { active_bg } else { inactive_bg })
            .hover(move |s| s.bg(hover_bg))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.select_tab(idx, window, cx);
            }))
            .context_menu(move |menu, _, _| {
                let a_close = menu_app.clone();
                let a_others = menu_app.clone();
                let a_right = menu_app.clone();
                let a_left = menu_app.clone();
                let a_all = menu_app.clone();
                let a_dup = menu_app.clone();
                let mut m = menu
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "tabs.close"))
                            .icon(IconName::X)
                            .on_click(move |_, window, cx| {
                                a_close.update(cx, |app, cx| app.close_tab(idx, window, cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "tabs.close_others"))
                            .icon(IconName::X)
                            .on_click(move |_, window, cx| {
                                a_others.update(cx, |app, cx| app.close_other_tabs(idx, window, cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "tabs.close_right"))
                            .icon(IconName::ChevronRight)
                            .on_click(move |_, window, cx| {
                                a_right.update(cx, |app, cx| app.close_tabs_to_right(idx, window, cx));
                            }),
                    )
                    .item({
                        let a_reopen = menu_app.clone();
                        PopupMenuItem::new(ferrumdb_core::t(locale, "tabs.reopen_closed"))
                            .icon(IconName::Undo2)
                            .on_click(move |_, window, cx| {
                                a_reopen.update(cx, |app, cx| app.reopen_last_closed_tab(window, cx));
                            })
                    })
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "tabs.close_left"))
                            .icon(IconName::ChevronLeft)
                            .on_click(move |_, window, cx| {
                                a_left.update(cx, |app, cx| app.close_tabs_to_left(idx, window, cx));
                            }),
                    )
                    .item(
                        PopupMenuItem::new(ferrumdb_core::t(locale, "tabs.close_all"))
                            .icon(IconName::Trash)
                            .on_click(move |_, _, cx| {
                                a_all.update(cx, |app, cx| app.close_all_tabs(cx));
                            }),
                    );
                if is_script {
                    let a_bind = menu_app.clone();
                    let a_ren = menu_app.clone();
                    let a_pin = menu_app.clone();
                    m = m
                        .separator()
                        .item(
                            PopupMenuItem::new(if is_pinned {
                                ferrumdb_core::t(locale, "tabs.unpin")
                            } else {
                                ferrumdb_core::t(locale, "tabs.pin")
                            })
                            .icon(IconName::Bookmark)
                            .on_click(move |_, _, cx| {
                                a_pin.update(cx, |app, cx| {
                                    app.toggle_pin_tab(idx, cx);
                                });
                            }),
                        )
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(locale, "tabs.rename"))
                                .icon(IconName::Pencil)
                                .on_click(move |_, window, cx| {
                                    a_ren.update(cx, |app, cx| {
                                        app.start_rename_tab(idx, window, cx);
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(locale, "tabs.duplicate"))
                                .icon(IconName::Copy)
                                .on_click(move |_, window, cx| {
                                    a_dup.update(cx, |app, cx| {
                                        app.select_tab(idx, window, cx);
                                        app.duplicate_active_tab(window, cx);
                                    });
                                }),
                        )
                        .item(
                            PopupMenuItem::new(ferrumdb_core::t(locale, "tabs.bind_connection"))
                                .icon(IconName::Database)
                                .on_click(move |_, window, cx| {
                                    a_bind.update(cx, |app, cx| {
                                        app.select_tab(idx, window, cx);
                                        app.bind_active_script_to_current_connection(cx);
                                    });
                                }),
                        );
                } else {
                    let a_pin = menu_app.clone();
                    m = m.separator().item(
                        PopupMenuItem::new(if is_pinned {
                            ferrumdb_core::t(locale, "tabs.unpin")
                        } else {
                            ferrumdb_core::t(locale, "tabs.pin")
                        })
                        .icon(IconName::Bookmark)
                        .on_click(move |_, _, cx| {
                            a_pin.update(cx, |app, cx| {
                                app.toggle_pin_tab(idx, cx);
                            });
                        }),
                    );
                }
                m
            })
            .when(is_pinned, |el| el.child(div().text_xs().child("📌")))
            .child(Icon::new(icon).size_3p5().text_color(muted))
            .child(div().text_sm().child(title))
            .when(show_close && !is_pinned, |el| {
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
            div().px_1().child(
                Button::new("new-sql-tab")
                    .ghost()
                    .small()
                    .icon(IconName::Plus)
                    .tooltip(ferrumdb_core::t(locale, "tabs.new_script_tooltip"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.new_tab(window, cx);
                    })),
            ),
        )
}

pub fn render_tab_rename_modal(
    name_input: &Entity<InputState>,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let locale = cx.entity().read(cx).preferences.locale;
    let bg = theme.background;
    let border_color = theme.border;
    div()
        .id("tab-rename-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x00000066))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_rename_tab(cx);
        }))
        .child(
            div()
                .id("tab-rename-card")
                .w(px(360.))
                .bg(bg)
                .border_1()
                .border_color(border_color)
                .rounded_md()
                .shadow_lg()
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(div().text_sm().font_semibold().child(ferrumdb_core::t(locale, "tabs.rename_title")))
                .child(Input::new(name_input).small())
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap_2()
                        .child(
                            Button::new("tab-rename-cancel")
                                .outline()
                                .small()
                                .label(ferrumdb_core::t(locale, "common.cancel"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_rename_tab(cx);
                                })),
                        )
                        .child(
                            Button::new("tab-rename-save")
                                .primary()
                                .small()
                                .label(ferrumdb_core::t(locale, "tabs.rename_confirm"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.submit_rename_tab(cx);
                                })),
                        ),
                ),
        )
}
