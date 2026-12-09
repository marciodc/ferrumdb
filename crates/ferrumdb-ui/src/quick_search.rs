use crate::app::{FerrumDbApp, NavObjectKind};
use ferrumdb_core::{ConnectionConfig, ConnectionId, SqlSnippet, TableInfo};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{ActiveTheme as _, Icon, Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum QuickCommand {
    NewSqlTab,
    OpenPreferences,
    OpenTransfer,
    OpenCompare,
    ExportData,
    ImportCsv,
    ToggleTheme,
}

impl QuickCommand {
    pub const ALL: &'static [(QuickCommand, &'static str)] = &[
        (QuickCommand::NewSqlTab, "quick_search.cmd.new_sql_tab"),
        (QuickCommand::OpenPreferences, "quick_search.cmd.preferences"),
        (QuickCommand::OpenTransfer, "quick_search.cmd.transfer"),
        (QuickCommand::OpenCompare, "quick_search.cmd.compare"),
        (QuickCommand::ExportData, "quick_search.cmd.export"),
        (QuickCommand::ImportCsv, "quick_search.cmd.import_csv"),
        (QuickCommand::ToggleTheme, "quick_search.cmd.toggle_theme"),
    ];
}

#[derive(Clone)]
pub enum QuickSearchTarget {
    Table(String),
    Connection(ConnectionId),
    NavObject(String),
    Snippet(String),
    Command(QuickCommand),
}

/// Renders the DBeaver-style Quick Search modal for tables, views, objects, connections, scripts, commands, and data search.
#[allow(clippy::too_many_arguments)]
pub fn render_quick_search_modal(
    input: &Entity<InputState>,
    query: &str,
    active_schema: Option<&str>,
    tables: &[TableInfo],
    nav_objects: &HashMap<NavObjectKind, Vec<String>>,
    connections: &[ConnectionConfig],
    snippets: &[SqlSnippet],
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let locale = crate::app::current_locale(cx);
    let bg = theme.background;
    let sidebar_bg = theme.sidebar;
    let border_color = theme.border;
    let muted = theme.muted_foreground;
    let hover_bg = theme.accent;
    let needle = query.trim().to_lowercase();

    let mut matches: Vec<(IconName, &'static str, String, QuickSearchTarget)> = Vec::new();

    for tbl in tables {
        if needle.is_empty() || tbl.name.to_lowercase().contains(&needle) {
            let kind = if tbl.is_view {
                ferrumdb_core::t(locale, "quick_search.kind.view")
            } else {
                ferrumdb_core::t(locale, "quick_search.kind.table")
            };
            let icon = if tbl.is_view {
                IconName::Eye
            } else {
                IconName::Table
            };
            matches.push((
                icon,
                kind,
                tbl.name.clone(),
                QuickSearchTarget::Table(tbl.name.clone()),
            ));
        }
    }

    for (kind, label_key, icon) in [
        (NavObjectKind::Indexes, "quick_search.kind.index", IconName::Hash),
        (NavObjectKind::Functions, "quick_search.kind.function", IconName::Code),
        (NavObjectKind::Sequences, "quick_search.kind.sequence", IconName::List),
        (NavObjectKind::Triggers, "quick_search.kind.trigger", IconName::Zap),
        (NavObjectKind::Types, "quick_search.kind.type", IconName::Braces),
        (NavObjectKind::Roles, "quick_search.kind.role", IconName::Shield),
    ] {
        if let Some(items) = nav_objects.get(&kind) {
            let label = ferrumdb_core::t(locale, label_key);
            for name in items {
                if needle.is_empty() || name.to_lowercase().contains(&needle) {
                    matches.push((
                        icon,
                        label,
                        name.clone(),
                        QuickSearchTarget::NavObject(name.clone()),
                    ));
                }
            }
        }
    }

    for conn in connections {
        if needle.is_empty() || conn.name.to_lowercase().contains(&needle) {
            matches.push((
                IconName::Database,
                ferrumdb_core::t(locale, "quick_search.kind.connection"),
                conn.name.clone(),
                QuickSearchTarget::Connection(conn.id),
            ));
        }
    }

    for snip in snippets {
        if needle.is_empty() || snip.title.to_lowercase().contains(&needle) {
            matches.push((
                IconName::FileCode,
                ferrumdb_core::t(locale, "quick_search.kind.snippet"),
                snip.title.clone(),
                QuickSearchTarget::Snippet(snip.sql.clone()),
            ));
        }
    }

    let cmd_kind = ferrumdb_core::t(locale, "quick_search.kind.command");
    for (cmd, label_key) in QuickCommand::ALL {
        let label = ferrumdb_core::t(locale, label_key);
        if needle.is_empty() || label.to_lowercase().contains(&needle) {
            matches.push((
                IconName::Terminal,
                cmd_kind,
                label.to_string(),
                QuickSearchTarget::Command(*cmd),
            ));
        }
    }

    matches.truncate(40);
    let schema_owned = active_schema.map(str::to_string);

    div()
        .id("quick-search-backdrop")
        .occlude()
        .absolute()
        .inset_0()
        .bg(rgba(0x00000066))
        .flex()
        .items_start()
        .justify_center()
        .pt(px(72.))
        .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_quick_search(cx);
        }))
        .child(
            div()
                .id("quick-search-card")
                .w(px(540.))
                .max_h(px(440.))
                .bg(bg)
                .border_1()
                .border_color(border_color)
                .rounded_md()
                .shadow_lg()
                .flex()
                .flex_col()
                .overflow_hidden()
                .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .py_2()
                        .bg(sidebar_bg)
                        .border_b_1()
                        .border_color(border_color)
                        .child(Icon::new(IconName::Search).size_4())
                        .child(div().flex_1().child(Input::new(input)))
                        .when(!query.is_empty(), |el| {
                            let needle = query.to_string();
                            el.child(
                                Button::new("quick-search-data-btn")
                                    .primary()
                                    .xsmall()
                                    .label("Buscar Dados (Enter)")
                                    .tooltip("Pesquisar este texto em todas as tabelas do banco")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.close_quick_search(cx);
                                        this.search_data_across_tables(needle.clone(), window, cx);
                                    })),
                            )
                        })
                        .child(
                            Button::new("close-quick-search")
                                .ghost()
                                .small()
                                .icon(IconName::X)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_quick_search(cx);
                                })),
                        ),
                )
                .child(
                    div()
                        .id("quick-search-results")
                        .flex_1()
                        .overflow_y_scroll()
                        .p_1()
                        .flex()
                        .flex_col()
                        .when(matches.is_empty(), |el| {
                            el.child(
                                div()
                                    .p_4()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(ferrumdb_core::t(locale, "quick_search.empty")),
                            )
                        })
                        .children(matches.into_iter().enumerate().map(
                            |(idx, (icon, kind_label, name, target))| {
                                let sch = schema_owned.clone();
                                div()
                                    .id(("qs-item", idx))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px_2p5()
                                    .py_1p5()
                                    .rounded_sm()
                                    .text_xs()
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(hover_bg))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.activate_quick_search_target(
                                            &target,
                                            sch.as_deref(),
                                            window,
                                            cx,
                                        );
                                    }))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .child(Icon::new(icon).size_3p5())
                                            .child(div().font_semibold().child(name)),
                                    )
                                    .child(div().text_color(muted).child(kind_label))
                            },
                        )),
                ),
        )
}
