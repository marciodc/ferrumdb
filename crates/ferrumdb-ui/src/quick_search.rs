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
        (QuickCommand::NewSqlTab, "Nova Aba SQL"),
        (QuickCommand::OpenPreferences, "Preferências"),
        (QuickCommand::OpenTransfer, "Transferir Dados (Banco → Banco)"),
        (QuickCommand::OpenCompare, "Comparar Esquemas (Diff)"),
        (QuickCommand::ExportData, "Exportar Dados..."),
        (QuickCommand::ImportCsv, "Importar CSV..."),
        (QuickCommand::ToggleTheme, "Alternar Tema Claro/Escuro"),
    ];
}

#[derive(Clone)]
pub enum QuickSearchTarget {
    Table(String),
    Connection(ConnectionId),
    NavObject(String),
    Snippet(String),
    Command(QuickCommand),
    DataSearch(String),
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
    let bg = theme.background;
    let sidebar_bg = theme.sidebar;
    let border_color = theme.border;
    let muted = theme.muted_foreground;
    let hover_bg = theme.accent;
    let needle = query.trim().to_lowercase();

    let mut matches: Vec<(IconName, &'static str, String, QuickSearchTarget)> = Vec::new();

    for tbl in tables {
        if needle.is_empty() || tbl.name.to_lowercase().contains(&needle) {
            let kind = if tbl.is_view { "View" } else { "Tabela" };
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

    for (kind, label, icon) in [
        (NavObjectKind::Indexes, "Índice", IconName::Hash),
        (NavObjectKind::Functions, "Função", IconName::Code),
        (NavObjectKind::Sequences, "Sequência", IconName::List),
        (NavObjectKind::Triggers, "Trigger", IconName::Zap),
        (NavObjectKind::Types, "Tipo", IconName::Braces),
        (NavObjectKind::Roles, "Role/Usuário", IconName::Shield),
    ] {
        if let Some(items) = nav_objects.get(&kind) {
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
                "Conexão",
                conn.name.clone(),
                QuickSearchTarget::Connection(conn.id),
            ));
        }
    }

    for snip in snippets {
        if needle.is_empty() || snip.title.to_lowercase().contains(&needle) {
            matches.push((
                IconName::FileCode,
                "Snippet/Script",
                snip.title.clone(),
                QuickSearchTarget::Snippet(snip.sql.clone()),
            ));
        }
    }

    for (cmd, label) in QuickCommand::ALL {
        if needle.is_empty() || label.to_lowercase().contains(&needle) {
            matches.push((
                IconName::Terminal,
                "Comando",
                (*label).to_string(),
                QuickSearchTarget::Command(*cmd),
            ));
        }
    }

    if !needle.is_empty() {
        matches.push((
            IconName::Search,
            "Busca em Dados",
            format!("Buscar '{}' nas tabelas do banco...", query.trim()),
            QuickSearchTarget::DataSearch(query.trim().to_string()),
        ));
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
                                    .child("Nenhum objeto encontrado."),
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
