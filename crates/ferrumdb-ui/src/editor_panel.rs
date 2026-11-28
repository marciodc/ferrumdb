use crate::app::FerrumDbApp;
use crate::tabs::{QueryTab, render_tabs_bar};
use gpui_kit::assets::IconName;
use gpui_kit::base::Disableable as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui_kit::component::{ActiveTheme as _, Placement};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Renders the SQL Editor pane with tabs on top and a DBeaver-style vertical
/// icon action strip on the left side of the editor.
#[allow(clippy::too_many_arguments)]
pub fn render_editor_panel(
    tabs: &[QueryTab],
    active_tab: usize,
    active_editor: &Entity<EditorState>,
    auto_begin_tx: bool,
    is_read_only: bool,
    is_production: bool,
    query_running: bool,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let border_color = theme.border;
    let sidebar_bg = theme.sidebar;
    let tabs_bar = render_tabs_bar(tabs, active_tab, cx);
    let editor_entity = active_editor.clone();
    let env_strip = if is_production {
        Some(rgb(0xdc2626))
    } else if is_read_only {
        Some(rgb(0x2563eb))
    } else {
        None
    };

    div()
        .flex()
        .flex_col()
        .size_full()
        .when_some(env_strip, |el, color| el.child(div().h(px(2.)).w_full().bg(color)))
        .child(tabs_bar)
        .child(
            div()
                .flex()
                .flex_1()
                .h_full()
                .overflow_hidden()
                .child(
                    // DBeaver-style vertical SQL Editor icon strip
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
                                .icon(IconName::Play)
                                .tooltip("Executar instrução SQL (Ctrl+Enter)")
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.run_sql(window, cx);
                                })),
                        )
                        .child(
                            Button::new("run-sql-script")
                                .icon(IconName::ChevronsRight)
                                .disabled(query_running)
                                .tooltip("Executar script SQL completo (Alt+X)")
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.run_sql_script(window, cx);
                                })),
                        )
                        .child(
                            Button::new("cancel-sql-run")
                                .icon(IconName::Square)
                                .disabled(!query_running)
                                .tooltip("Cancelar consulta em execução")
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.cancel_running_query(cx);
                                })),
                        )
                        .child(
                            Button::new("explain-sql")
                                .icon(IconName::Zap)
                                .tooltip("Explain Plan")
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.explain_active_sql(cx);
                                })),
                        )
                        .child(
                            Button::new("format-sql")
                                .icon(IconName::Sparkles)
                                .tooltip("Formatar SQL (Ctrl+Shift+F)")
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.format_active_sql(window, cx);
                                })),
                        )
                        .child(
                            Button::new("clear-sql")
                                .icon(IconName::Trash)
                                .tooltip("Limpar editor atual")
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.clear_active_editor(window, cx);
                                })),
                        )
                        .child(
                            Button::new("import-csv")
                                .icon(IconName::FileUp)
                                .tooltip("Importar CSV da área de transferência")
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.import_csv_from_clipboard(window, cx);
                                })),
                        )
                        .child(
                            Button::new("import-csv-file")
                                .icon(IconName::FileSpreadsheet)
                                .tooltip("Importar arquivo .csv para SQL")
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.import_csv_file(window, cx);
                                })),
                        )
                        .child(
                            Button::new("open-sql-file")
                                .icon(IconName::FolderOpen)
                                .tooltip("Abrir script .sql")
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_sql_file(window, cx);
                                })),
                        )
                        .child(
                            Button::new("save-sql-file")
                                .icon(IconName::Save)
                                .tooltip("Salvar script .sql")
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.save_sql_file(window, cx);
                                })),
                        )
                        .child(
                            Button::new("save-snippet")
                                .icon(IconName::Bookmark)
                                .tooltip("Salvar SQL como Snippet")
                                .tooltip_placement(Placement::Right)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.save_active_sql_as_snippet(cx);
                                })),
                        )
                        .when(auto_begin_tx, |el| {
                            el.child(
                                Button::new("commit-tx")
                                    .icon(IconName::Check)
                                    .tooltip("Commit transação (COMMIT)")
                                    .tooltip_placement(Placement::Right)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.commit_transaction(cx);
                                    })),
                            )
                            .child(
                                Button::new("rollback-tx")
                                    .icon(IconName::Undo2)
                                    .tooltip("Rollback transação (ROLLBACK)")
                                    .tooltip_placement(Placement::Right)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.rollback_transaction(cx);
                                    })),
                            )
                        }),
                )
                .child(
                    div()
                        .id("sql-editor-surface")
                        .flex_1()
                        .h_full()
                        .overflow_hidden()
                        .p_2()
                        .child(Editor::new(&editor_entity).h(relative(1.)))
                        .context_menu({
                            let app_entity = cx.entity().clone();
                            move |menu, _window, _cx| {
                                let e1 = app_entity.clone();
                                let e2 = app_entity.clone();
                                let e3 = app_entity.clone();
                                let e4 = app_entity.clone();
                                let e5 = app_entity.clone();
                                let e6 = app_entity.clone();
                                let e7 = app_entity.clone();
                                menu.item(
                                    PopupMenuItem::new("Executar SQL (Ctrl+Enter)")
                                        .icon(IconName::Play)
                                        .on_click(move |_, window, cx| {
                                            e1.update(cx, |app, cx| app.run_sql(window, cx));
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new("Explain Plan")
                                        .icon(IconName::Zap)
                                        .on_click(move |_, _, cx| {
                                            e2.update(cx, |app, cx| app.explain_active_sql(cx));
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new("Formatar SQL (Ctrl+Shift+F)")
                                        .icon(IconName::Sparkles)
                                        .on_click(move |_, window, cx| {
                                            e3.update(cx, |app, cx| {
                                                app.format_active_sql(window, cx);
                                            });
                                        }),
                                )
                                .separator()
                                .item(
                                    PopupMenuItem::new("Nova Aba (Ctrl+T)")
                                        .icon(IconName::Plus)
                                        .on_click(move |_, window, cx| {
                                            e4.update(cx, |app, cx| app.new_tab(window, cx));
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new("Duplicar Aba (Ctrl+D)")
                                        .icon(IconName::Copy)
                                        .on_click(move |_, window, cx| {
                                            e5.update(cx, |app, cx| {
                                                app.duplicate_active_tab(window, cx);
                                            });
                                        }),
                                )
                                .item(
                                    PopupMenuItem::new("Salvar como Snippet")
                                        .icon(IconName::Bookmark)
                                        .on_click(move |_, _, cx| {
                                            e6.update(cx, |app, cx| {
                                                app.save_active_sql_as_snippet(cx);
                                            });
                                        }),
                                )
                                .separator()
                                .item(
                                    PopupMenuItem::new("Limpar Editor")
                                        .icon(IconName::Trash)
                                        .on_click(move |_, window, cx| {
                                            e7.update(cx, |app, cx| {
                                                app.clear_active_editor(window, cx);
                                            });
                                        }),
                                )
                            }
                        }),
                ),
        )
}
