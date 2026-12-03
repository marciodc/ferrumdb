use crate::app::FerrumDbApp;
use ferrumdb_core::{SavedTask, SavedTaskKind, TaskRunLog, Uuid};
use gpui_kit::assets::IconName;
use gpui_kit::base::Disableable as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{Sizable as _, StyledExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

fn task_kind_label(locale: ferrumdb_core::UiLocale, kind: &SavedTaskKind) -> &'static str {
    match kind {
        SavedTaskKind::SqlScript { .. } => "SQL",
        SavedTaskKind::DataTransfer { .. } => ferrumdb_core::t(locale, "tasks.kind.transfer"),
        SavedTaskKind::CsvExport { .. } => "Export CSV",
        SavedTaskKind::CsvImport { .. } => "Import CSV",
    }
}

fn task_detail_label(kind: &SavedTaskKind) -> String {
    match kind {
        SavedTaskKind::SqlScript { connection_name, sql } => {
            let preview: String = sql.split_whitespace().collect::<Vec<_>>().join(" ");
            let short = if preview.chars().count() > 64 {
                format!("{}…", preview.chars().take(64).collect::<String>())
            } else {
                preview
            };
            format!("{connection_name} • {short}")
        }
        SavedTaskKind::DataTransfer {
            source_connection,
            target_connection,
            plan,
        } => format!(
            "{source_connection} → {target_connection} ({})",
            plan.target_table
        ),
        SavedTaskKind::CsvExport {
            connection_name,
            output_path,
            ..
        } => format!("{connection_name} → {}", output_path.display()),
        SavedTaskKind::CsvImport {
            connection_name,
            table_name,
            input_path,
        } => format!("{} → {connection_name}.{table_name}", input_path.display()),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_tasks_panel(
    tasks: &[SavedTask],
    logs: &[TaskRunLog],
    selected_task_id: Option<Uuid>,
    task_running: bool,
    task_progress_label: Option<&str>,
    task_name_input: &Entity<InputState>,
    scroll_handle: &ScrollHandle,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let locale = cx.entity().read(cx).preferences.locale;
    let border_color = theme.border;
    let sidebar_bg = theme.sidebar;
    let hover_bg = theme.accent;
    let muted = theme.muted_foreground;
    let mono_font = theme.mono_font_family.clone();

    let filtered_logs: Vec<&TaskRunLog> = match selected_task_id {
        Some(id) => logs.iter().filter(|l| l.task_id == id).take(30).collect(),
        None => logs.iter().take(30).collect(),
    };

    div()
        .flex()
        .flex_col()
        .flex_1()
        .overflow_hidden()
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .px_2()
                .py_1()
                .bg(sidebar_bg)
                .border_b_1()
                .border_color(border_color)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .child(ferrumdb_core::tf(locale, "tasks.header", &[("count", &tasks.len().to_string())])),
                        )
                        .child(div().w(px(200.)).child(Input::new(task_name_input).small()))
                        .child(
                            Button::new("save-sql-task")
                                .ghost()
                                .small()
                                .icon(IconName::Save)
                                .label(ferrumdb_core::t(locale, "tasks.save_sql"))
                                .disabled(task_running)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.save_active_sql_task(window, cx);
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .when_some(task_progress_label, |el, msg| {
                            el.child(div().text_xs().text_color(muted).child(msg.to_string()))
                        })
                        .when(task_running, |el| {
                            el.child(
                                Button::new("cancel-running-task")
                                    .ghost()
                                    .small()
                                    .icon(IconName::X)
                                    .label(ferrumdb_core::t(locale, "common.cancel"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.cancel_running_task(cx);
                                    })),
                            )
                        })
                        .child(
                            Button::new("reload-tasks")
                                .ghost()
                                .small()
                                .icon(IconName::RefreshCw)
                                .label(ferrumdb_core::t(locale, "common.refresh"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.reload_tasks(cx);
                                })),
                        ),
                ),
        )
        .child(
            div()
                .id("tasks-scroll")
                .flex_1()
                .overflow_y_scroll()
                .track_scroll(scroll_handle)
                .p_2()
                .flex()
                .flex_col()
                .gap_2()
                .when(tasks.is_empty(), |el| {
                    el.child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(ferrumdb_core::t(locale, "tasks.empty")),
                    )
                })
                .children(tasks.iter().enumerate().map(|(idx, task)| {
                    let is_selected = selected_task_id == Some(task.id);
                    let id_select = task.id;
                    let id_run = task.id;
                    let id_del = task.id;
                    let status_text = task.last_status.clone().unwrap_or_else(|| ferrumdb_core::t(locale, "tasks.never_run").to_string());
                    div()
                        .id(("task-row", idx))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_2()
                        .px_2()
                        .py_1()
                        .rounded_sm()
                        .border_1()
                        .border_color(border_color)
                        .when(is_selected, |el| el.bg(hover_bg))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.select_saved_task(id_select, cx);
                        }))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .overflow_hidden()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .child(task.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .px_1()
                                                .rounded_sm()
                                                .border_1()
                                                .border_color(border_color)
                                                .child(task_kind_label(locale, &task.kind)),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(muted)
                                                .truncate()
                                                .child(status_text),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(muted)
                                        .font_family(mono_font.clone())
                                        .truncate()
                                        .child(task_detail_label(&task.kind)),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    Button::new(("run-task", idx))
                                        .ghost()
                                        .small()
                                        .icon(IconName::Play)
                                        .label(ferrumdb_core::t(locale, "tasks.run"))
                                        .disabled(task_running)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.run_saved_task(id_run, cx);
                                        })),
                                )
                                .child(
                                    Button::new(("del-task", idx))
                                        .ghost()
                                        .small()
                                        .icon(IconName::Trash)
                                        .tooltip(ferrumdb_core::t(locale, "tasks.delete_tooltip"))
                                        .disabled(task_running)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.delete_saved_task(id_del, cx);
                                        })),
                                ),
                        )
                }))
                .child(
                    div()
                        .mt_2()
                        .pt_2()
                        .border_t_1()
                        .border_color(border_color)
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .child(ferrumdb_core::tf(locale, "tasks.logs_header", &[("count", &filtered_logs.len().to_string())])),
                        )
                        .when(filtered_logs.is_empty(), |el| {
                            el.child(
                                div()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(ferrumdb_core::t(locale, "tasks.logs_empty")),
                            )
                        })
                        .children(filtered_logs.into_iter().map(|log| {
                            let badge = if log.cancelled {
                                ferrumdb_core::t(locale, "tasks.badge.cancelled")
                            } else if log.success {
                                ferrumdb_core::t(locale, "common.ok")
                            } else {
                                ferrumdb_core::t(locale, "tasks.badge.error")
                            };
                            div()
                                .p_2()
                                .rounded_sm()
                                .border_1()
                                .border_color(border_color)
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .text_xs()
                                        .child(
                                            div()
                                                .font_semibold()
                                                .child(format!("[{badge}] {} ({} ms)", log.task_name, log.elapsed_ms)),
                                        )
                                        .child(
                                            div()
                                                .text_color(muted)
                                                .truncate()
                                                .child(log.summary.clone()),
                                        ),
                                )
                                .when(!log.step_logs.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .text_xs()
                                            .font_family(mono_font.clone())
                                            .text_color(muted)
                                            .children(log.step_logs.iter().map(|s| div().child(format!("• {s}")))),
                                    )
                                })
                                .when(!log.errors.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .text_xs()
                                            .font_family(mono_font.clone())
                                            .children(log.errors.iter().map(|e| div().child(format!("✗ {e}")))),
                                    )
                                })
                        })),
                ),
        )
}
