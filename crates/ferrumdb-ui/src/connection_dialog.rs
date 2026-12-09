use crate::app::FerrumDbApp;
use ferrumdb_core::{
    ConnectionId, ConnectionType, DriverKind, IsolationLevel, NavigatorViewMode, ScriptErrorPolicy,
    SslMode,
};
use gpui_kit::assets::IconName;
use gpui_kit::base::Disableable as _;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::StyledExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Active tab inside the DBeaver-style Connection Settings modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConnectionModalTab {
    #[default]
    Main,
    DriverProperties,
    Initialization,
    Ssl,
    Ssh,
    General,
    Metadata,
    ErrorsTimeouts,
    ConnectionTypes,
}

/// State for the "New Connection" modal dialog for the registered drivers.
pub struct ConnectionFormState {
    pub visible: bool,
    pub wizard_step: u8,
    pub driver_category: &'static str,
    pub driver_sort_by_title: bool,
    pub driver_search_input: Entity<InputState>,
    pub connect_by_url: bool,
    pub show_all_databases: bool,
    pub active_tab: ConnectionModalTab,
    pub editing_id: Option<ConnectionId>,
    pub project: String,
    pub driver: DriverKind,
    pub ssl_mode: SslMode,
    pub read_only: bool,
    pub block_ddl: bool,
    pub block_dml: bool,
    pub block_export: bool,
    pub is_production: bool,
    pub connection_type: ConnectionType,
    pub confirm_sql_execution: bool,
    pub confirm_data_changes: bool,
    pub auto_begin_transaction: bool,
    pub isolation_level: IsolationLevel,
    pub navigator_view: NavigatorViewMode,
    pub script_error_policy: ScriptErrorPolicy,
    pub ask_password: bool,
    pub ssh_enabled: bool,
    pub prop_entries: Vec<(String, String)>,
    pub name_input: Entity<InputState>,
    pub description_input: Entity<InputState>,
    pub url_input: Entity<InputState>,
    pub path_input: Entity<InputState>,
    pub host_input: Entity<InputState>,
    pub port_input: Entity<InputState>,
    pub database_input: Entity<InputState>,
    pub user_input: Entity<InputState>,
    pub password_input: Entity<InputState>,
    pub prop_key_input: Entity<InputState>,
    pub prop_val_input: Entity<InputState>,
    pub bootstrap_input: Entity<InputState>,
    pub keep_alive_input: Entity<InputState>,
    pub max_rows_override_input: Entity<InputState>,
    pub ssl_ca_input: Entity<InputState>,
    pub ssl_cert_input: Entity<InputState>,
    pub ssl_key_input: Entity<InputState>,
    pub ssh_host_input: Entity<InputState>,
    pub ssh_port_input: Entity<InputState>,
    pub ssh_user_input: Entity<InputState>,
    pub ssh_key_input: Entity<InputState>,
    pub ssh_passphrase_input: Entity<InputState>,
    pub ssh_local_port_input: Entity<InputState>,
    pub filter_include_input: Entity<InputState>,
    pub filter_exclude_input: Entity<InputState>,
    pub connect_timeout_input: Entity<InputState>,
    pub query_timeout_input: Entity<InputState>,
    /// Result of the last "Testar" check: `Some((success, message))`.
    pub test_status: Option<(bool, String)>,
}

impl ConnectionFormState {
    pub fn new(window: &mut Window, cx: &mut Context<FerrumDbApp>) -> Self {
        Self {
            visible: false,
            wizard_step: 0,
            driver_category: "Todos",
            driver_sort_by_title: false,
            driver_search_input: cx
                .new(|cx| InputState::new(window, cx).placeholder("Digite parte do banco de dados...")),
            connect_by_url: false,
            show_all_databases: false,
            active_tab: ConnectionModalTab::Main,
            editing_id: None,
            project: "General".to_string(),
            driver: DriverKind::Sqlite,
            ssl_mode: SslMode::Prefer,
            read_only: false,
            block_ddl: false,
            block_dml: false,
            block_export: false,
            is_production: false,
            connection_type: ConnectionType::Dev,
            confirm_sql_execution: false,
            confirm_data_changes: false,
            auto_begin_transaction: false,
            isolation_level: IsolationLevel::DriverDefault,
            navigator_view: NavigatorViewMode::Advanced,
            script_error_policy: ScriptErrorPolicy::StopOnError,
            ask_password: false,
            ssh_enabled: false,
            prop_entries: Vec::new(),
            name_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx).placeholder(ferrumdb_core::t(l, "conn.ph.name"))
            }),
            description_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx).placeholder(ferrumdb_core::t(l, "conn.ph.desc"))
            }),
            url_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx).placeholder(ferrumdb_core::t(l, "conn.ph.url"))
            }),
            path_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx).placeholder(ferrumdb_core::t(l, "conn.ph.path"))
            }),
            host_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx).placeholder(ferrumdb_core::t(l, "conn.ph.host"))
            }),
            port_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx)
                    .placeholder(ferrumdb_core::tf(l, "conn.ph.port", &[("port", "5432")]))
            }),
            database_input: cx.new(|cx| InputState::new(window, cx).placeholder("Database")),
            user_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx).placeholder(ferrumdb_core::t(l, "conn.ph.user"))
            }),
            password_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx)
                    .placeholder(ferrumdb_core::t(l, "conn.ph.password"))
                    .masked(true)
            }),
            prop_key_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx).placeholder(ferrumdb_core::t(l, "conn.ph.prop_key"))
            }),
            prop_val_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx).placeholder(ferrumdb_core::t(l, "conn.ph.prop_val"))
            }),
            bootstrap_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx).placeholder(ferrumdb_core::t(l, "conn.ph.bootstrap"))
            }),
            keep_alive_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx).placeholder(ferrumdb_core::t(l, "conn.ph.keep_alive"))
            }),
            max_rows_override_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx).placeholder(ferrumdb_core::t(l, "conn.ph.max_rows"))
            }),
            ssl_ca_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx).placeholder(ferrumdb_core::t(l, "conn.ph.ssl_ca"))
            }),
            ssl_cert_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx).placeholder(ferrumdb_core::t(l, "conn.ph.ssl_cert"))
            }),
            ssl_key_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx).placeholder(ferrumdb_core::t(l, "conn.ph.ssl_key"))
            }),
            ssh_host_input: cx.new(|cx| InputState::new(window, cx).placeholder("SSH Host")),
            ssh_port_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx).placeholder(ferrumdb_core::t(l, "conn.ph.ssh_port"))
            }),
            ssh_user_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx).placeholder(ferrumdb_core::t(l, "conn.ph.ssh_user"))
            }),
            ssh_key_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx).placeholder(ferrumdb_core::t(l, "conn.ph.ssh_key"))
            }),
            ssh_passphrase_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx)
                    .placeholder(ferrumdb_core::t(l, "conn.ph.ssh_passphrase"))
                    .masked(true)
            }),
            ssh_local_port_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx).placeholder(ferrumdb_core::t(l, "conn.ph.ssh_local_port"))
            }),
            filter_include_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx).placeholder(ferrumdb_core::t(l, "conn.ph.filter_include"))
            }),
            filter_exclude_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx).placeholder(ferrumdb_core::t(l, "conn.ph.filter_exclude"))
            }),
            connect_timeout_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx).placeholder(ferrumdb_core::t(l, "conn.ph.connect_timeout"))
            }),
            query_timeout_input: cx.new(|cx| {
                let l = crate::app::current_locale(cx);
                InputState::new(window, cx).placeholder(ferrumdb_core::t(l, "conn.ph.query_timeout"))
            }),
            test_status: None,
        }
    }
}

fn render_network_profiles_bar(
    id_prefix: &'static str,
    profiles: Vec<crate::preferences_modal::NetworkProfile>,
    muted: Hsla,
    border_color: Hsla,
    cx: &mut Context<FerrumDbApp>,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .p_2()
        .rounded_sm()
        .border_1()
        .border_color(border_color)
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child(ferrumdb_core::t(
                            crate::app::current_locale(cx),
                            "conn.net_profiles.title",
                        )),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(
                            Button::new(SharedString::from(format!("{id_prefix}-save-np")))
                                .xsmall()
                                .outline()
                                .label("Salvar como Perfil")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.save_connection_form_as_network_profile(window, cx);
                                })),
                        )
                        .child(
                            Button::new(SharedString::from(format!("{id_prefix}-manage-np")))
                                .xsmall()
                                .outline()
                                .label("Gerenciar...")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_preferences_section(
                                        crate::preferences_modal::PreferencesSection::Network,
                                        window,
                                        cx,
                                    );
                                })),
                        ),
                ),
        )
        .when(!profiles.is_empty(), |box_el| {
            box_el.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_1()
                    .children(profiles.into_iter().enumerate().map(|(idx, p)| {
                        Button::new((id_prefix, idx))
                            .xsmall()
                            .outline()
                            .label(p.name)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.apply_network_profile_to_connection_form(idx, window, cx);
                            }))
                    })),
            )
        })
}

pub(crate) fn driver_badge_color(driver: &DriverKind) -> Rgba {
    match driver {
        DriverKind::PostgreSql => rgb(0x2563eb),
        DriverKind::MySql => rgb(0x0284c7),
        DriverKind::MariaDb => rgb(0xb45309),
        DriverKind::Oracle => rgb(0xdc2626),
        DriverKind::Redis => rgb(0xb91c1c),
        DriverKind::MongoDb => rgb(0x16a34a),
        DriverKind::Sqlite => rgb(0x0ea5e9),
        DriverKind::SqlServer => rgb(0xdc2626),
        DriverKind::ClickHouse => rgb(0xca8a04),
        DriverKind::DuckDb => rgb(0xd97706),
        DriverKind::Odbc => rgb(0x475569),
        DriverKind::Custom(_) => rgb(0x64748b),
    }
}

pub(crate) fn driver_short_code(driver: &DriverKind) -> &'static str {
    match driver {
        DriverKind::PostgreSql => "PG",
        DriverKind::MySql => "MY",
        DriverKind::MariaDb => "MA",
        DriverKind::Oracle => "ORA",
        DriverKind::Redis => "RD",
        DriverKind::MongoDb => "MG",
        DriverKind::Sqlite => "SQ",
        DriverKind::SqlServer => "MS",
        DriverKind::ClickHouse => "CH",
        DriverKind::DuckDb => "DK",
        DriverKind::Odbc => "OD",
        DriverKind::Custom(_) => "DB",
    }
}

pub(crate) fn render_driver_badge_sm(driver: &DriverKind) -> AnyElement {
    div()
        .min_w(px(20.))
        .h(px(16.))
        .px_1()
        .rounded_xs()
        .bg(driver_badge_color(driver))
        .text_color(rgb(0xffffff))
        .text_size(px(9.))
        .font_bold()
        .flex()
        .items_center()
        .justify_center()
        .flex_shrink_0()
        .child(driver_short_code(driver))
        .into_any_element()
}

fn driver_matches_category(driver: &DriverKind, cat: &str, connectable: bool) -> bool {
    match cat {
        "Todos" => true,
        "Popular" => connectable,
        "SQL" => !matches!(driver, DriverKind::Redis | DriverKind::MongoDb),
        "NoSQL" => matches!(driver, DriverKind::Redis | DriverKind::MongoDb),
        "Analítico" => matches!(driver, DriverKind::ClickHouse | DriverKind::DuckDb),
        "Arquivos" => matches!(driver, DriverKind::Sqlite | DriverKind::DuckDb),
        "Incorporado" => matches!(driver, DriverKind::Sqlite | DriverKind::DuckDb),
        "Em breve" => !connectable,
        _ => true,
    }
}

fn render_driver_wizard_step(
    form: &ConnectionFormState,
    projects: &[String],
    cx: &mut Context<FerrumDbApp>,
) -> Div {
    let theme = cx.theme();
    let locale = crate::app::current_locale(cx);
    let border_color = theme.border;
    let sidebar_bg = theme.sidebar;
    let hover_bg = theme.accent;
    let fg = theme.foreground;
    let muted = theme.muted_foreground;
    let search_q = form
        .driver_search_input
        .read(cx)
        .value()
        .trim()
        .to_ascii_lowercase();
    let active_cat = form.driver_category;
    let sort_by_title = form.driver_sort_by_title;

    let mut entries: Vec<(DriverKind, bool)> = vec![
        (DriverKind::PostgreSql, true),
        (DriverKind::MySql, true),
        (DriverKind::MariaDb, true),
        (DriverKind::Oracle, true),
        (DriverKind::Redis, true),
        (DriverKind::MongoDb, true),
        (DriverKind::Sqlite, true),
    ];
    for planned in DriverKind::PLANNED {
        entries.push((planned.clone(), false));
    }
    entries.retain(|(d, conn)| {
        driver_matches_category(d, active_cat, *conn)
            && (search_q.is_empty() || d.display_name().to_ascii_lowercase().contains(&search_q))
    });
    if sort_by_title {
        entries.sort_by(|(a, _), (b, _)| a.display_name().cmp(b.display_name()));
    }

    let categories = [
        ("Todos", ferrumdb_core::t(locale, "conn.cat.all")),
        ("Popular", ferrumdb_core::t(locale, "conn.cat.popular")),
        ("SQL", "SQL"),
        ("NoSQL", "NoSQL"),
        ("Analítico", ferrumdb_core::t(locale, "conn.cat.analytical")),
        ("Arquivos", ferrumdb_core::t(locale, "conn.cat.files")),
        ("Incorporado", ferrumdb_core::t(locale, "conn.cat.embedded")),
        ("Em breve", ferrumdb_core::t(locale, "conn.cat.coming_soon")),
    ];

    div()
        .flex_1()
        .flex()
        .flex_col()
        .overflow_hidden()
        .p_4()
        .gap_3()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(div().text_sm().font_semibold().child(ferrumdb_core::t(locale, "conn.wiz.title")))
                .child(
                    div()
                        .text_xs()
                        .text_color(muted)
                        .child(ferrumdb_core::t(locale, "conn.wiz.subtitle")),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .child(div().flex_1().child(Input::new(&form.driver_search_input).small()))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .text_xs()
                        .child(div().text_color(muted).child(ferrumdb_core::t(locale, "conn.wiz.sort_by")))
                        .child({
                            let b = Button::new("conn-sort-title")
                                .xsmall()
                                .label(ferrumdb_core::t(locale, "conn.wiz.sort_title"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.set_form_driver_sort(true, cx);
                                }));
                            if sort_by_title { b.primary() } else { b.outline() }
                        })
                        .child({
                            let b = Button::new("conn-sort-score")
                                .xsmall()
                                .label(ferrumdb_core::t(locale, "conn.wiz.sort_score"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.set_form_driver_sort(false, cx);
                                }));
                            if !sort_by_title { b.primary() } else { b.outline() }
                        }),
                ),
        )
        .child(
            div()
                .flex_1()
                .flex()
                .gap_3()
                .overflow_hidden()
                .child(
                    div()
                        .w(px(165.))
                        .h_full()
                        .bg(sidebar_bg)
                        .border_1()
                        .border_color(border_color)
                        .rounded_sm()
                        .p_1p5()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .children(categories.into_iter().enumerate().map(|(ix, (cat, label))| {
                            let active = active_cat == cat;
                            div()
                                .id(("conn-cat", ix))
                                .px_2()
                                .py_1()
                                .rounded_sm()
                                .text_xs()
                                .cursor_pointer()
                                .bg(if active { Hsla::from(rgb(0x2563eb)) } else { sidebar_bg })
                                .text_color(if active { Hsla::from(rgb(0xffffff)) } else { fg })
                                .when(active, |el| el.font_semibold())
                                .when(!active, |el| el.hover(move |s| s.bg(hover_bg)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_form_driver_category(cat, cx);
                                }))
                                .child(label)
                        })),
                )
                .child(
                    div()
                        .id("conn-driver-grid")
                        .flex_1()
                        .h_full()
                        .border_1()
                        .border_color(border_color)
                        .rounded_sm()
                        .p_3()
                        .overflow_y_scroll()
                        .flex()
                        .flex_wrap()
                        .content_start()
                        .gap_2p5()
                        .children(entries.into_iter().enumerate().map(|(ix, (drv, connectable))| {
                            let selected = form.driver == drv;
                            let badge_bg = driver_badge_color(&drv);
                            let short = driver_short_code(&drv);
                            let label = drv.display_name().to_string();
                            let drv_click = drv.clone();
                            div()
                                .id(("conn-drv-card", ix))
                                .w(px(108.))
                                .h(px(92.))
                                .p_2()
                                .rounded_md()
                                .border_1()
                                .border_color(if selected {
                                    Hsla::from(rgb(0x2563eb))
                                } else {
                                    border_color
                                })
                                .bg(if selected {
                                    Hsla::from(rgb(0x2563eb))
                                } else {
                                    sidebar_bg
                                })
                                .text_color(if selected {
                                    Hsla::from(rgb(0xffffff))
                                } else if connectable {
                                    fg
                                } else {
                                    muted
                                })
                                .cursor_pointer()
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap_1p5()
                                .when(connectable, |el| {
                                    el.on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                                        this.set_form_driver(drv_click.clone(), window, cx);
                                        if ev.click_count() >= 2 {
                                            this.set_form_wizard_step(1, cx);
                                        }
                                    }))
                                })
                                .child(
                                    div()
                                        .w(px(36.))
                                        .h(px(36.))
                                        .rounded_md()
                                        .bg(badge_bg)
                                        .text_color(rgb(0xffffff))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_xs()
                                        .font_bold()
                                        .child(short),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_center()
                                        .truncate()
                                        .w_full()
                                        .child(if connectable {
                                            label
                                        } else {
                                            format!("{label} (em breve)")
                                        }),
                                )
                        })),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(div().text_xs().text_color(muted).child("Projeto:"))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_1()
                        .children(projects.iter().enumerate().map(|(ix, proj)| {
                            let active = form.project == *proj;
                            let p_name = proj.clone();
                            let b = Button::new(("conn-wiz-proj", ix))
                                .xsmall()
                                .label(proj.clone())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.set_form_project(p_name.clone(), cx);
                                }));
                            if active { b.primary() } else { b.outline() }
                        })),
                ),
        )
}

/// Renders the "New Connection" form as a centered modal overlay with backdrop.
pub fn render_connection_modal(
    form: &ConnectionFormState,
    projects: &[String],
    network_profiles: &[crate::preferences_modal::NetworkProfile],
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let locale = crate::app::current_locale(cx);
    let border_color = theme.border;
    let bg = theme.background;
    let sidebar_bg = theme.sidebar;
    let hover_bg = theme.accent;
    let fg = theme.foreground;
    let muted = theme.muted_foreground;
    let success_color = theme.success;
    let danger_color = theme.danger;
    let is_sqlite = form.driver == DriverKind::Sqlite;
    let is_pg = form.driver == DriverKind::PostgreSql;
    let show_wizard_step1 = form.wizard_step == 0 && form.editing_id.is_none();
    let host_preview = {
        let h = form.host_input.read(cx).value().trim().to_string();
        if h.is_empty() {
            "localhost".to_string()
        } else {
            h
        }
    };
    let modal_title = if form.editing_id.is_some() {
        ferrumdb_core::tf(locale, "conn.edit_title", &[("driver", form.driver.display_name())])
    } else if show_wizard_step1 {
        ferrumdb_core::t(locale, "conn.wiz.connect_title").to_string()
    } else if is_sqlite {
        ferrumdb_core::tf(locale, "conn.title_prefix", &[("target", form.driver.display_name())])
    } else {
        let target = format!("{}@{}", form.driver.display_name(), host_preview);
        ferrumdb_core::tf(locale, "conn.title_prefix", &[("target", &target)])
    };
    let is_read_only = form.read_only;
    let block_ddl = form.block_ddl;
    let block_dml = form.block_dml;
    let block_export = form.block_export;
    let conn_type = form.connection_type;
    let confirm_sql = form.confirm_sql_execution;
    let confirm_data = form.confirm_data_changes;
    let auto_begin = form.auto_begin_transaction;
    let isolation_level = form.isolation_level;
    let navigator_view = form.navigator_view;
    let script_error_policy = form.script_error_policy;
    let active_tab = form.active_tab;
    let test_status = form.test_status.clone();

    let render_tab_btn = |id: &'static str, tab: ConnectionModalTab, label: &'static str, cx: &mut Context<FerrumDbApp>| {
        let active = active_tab == tab
            || (tab == ConnectionModalTab::General
                && matches!(
                    active_tab,
                    ConnectionModalTab::Initialization
                        | ConnectionModalTab::Metadata
                        | ConnectionModalTab::ErrorsTimeouts
                        | ConnectionModalTab::ConnectionTypes
                ));
        div()
            .id(id)
            .px_3()
            .py_1p5()
            .text_xs()
            .cursor_pointer()
            .border_b_2()
            .border_color(if active {
                Hsla::from(rgb(0x2563eb))
            } else {
                gpui_kit::transparent_black()
            })
            .bg(if active { bg } else { sidebar_bg })
            .text_color(if active { fg } else { muted })
            .when(active, |el| el.font_semibold())
            .hover(move |s| s.bg(hover_bg))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.set_form_tab(tab, cx);
            }))
            .child(label)
    };

    div()
        .id("connection-modal-backdrop")
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(gpui_kit::black().opacity(0.45))
        .occlude()
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_connection_form(cx);
        }))
        .child(
            div()
                .id("connection-modal-card")
                .w(px(780.))
                .h(px(640.))
                .flex()
                .flex_col()
                .rounded_lg()
                .border_1()
                .border_color(border_color)
                .bg(bg)
                .text_color(fg)
                .shadow_lg()
                .overflow_hidden()
                .on_click(|_, _, cx| {
                    cx.stop_propagation();
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_4()
                        .py_2p5()
                        .bg(sidebar_bg)
                        .border_b_1()
                        .border_color(border_color)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().text_sm().font_semibold().child(modal_title)),
                        )
                        .child(
                            div()
                                .id("close-connection-modal")
                                .text_sm()
                                .text_color(muted)
                                .px_2()
                                .py_1()
                                .rounded_sm()
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_connection_form(cx);
                                }))
                                .child("×"),
                        ),
                )
                .child(if show_wizard_step1 {
                    render_driver_wizard_step(form, projects, cx).into_any_element()
                } else {
                    let drv_name = form.driver.display_name().to_string();
                    let drv_color = driver_badge_color(&form.driver);
                    let is_adv_subtab = matches!(
                        active_tab,
                        ConnectionModalTab::General
                            | ConnectionModalTab::Initialization
                            | ConnectionModalTab::Metadata
                            | ConnectionModalTab::ErrorsTimeouts
                            | ConnectionModalTab::ConnectionTypes
                    );
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .overflow_hidden()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .px_4()
                                .py_2p5()
                                .border_b_1()
                                .border_color(border_color)
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_0p5()
                                        .child(div().text_sm().font_bold().child(drv_name.clone()))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(muted)
                                                .child(ferrumdb_core::tf(
                                                    locale,
                                                    "conn.default_driver",
                                                    &[("driver", &drv_name)],
                                                )),
                                        ),
                                )
                                .child(
                                    div()
                                        .px_3()
                                        .py_1p5()
                                        .rounded_md()
                                        .bg(drv_color)
                                        .text_color(rgb(0xffffff))
                                        .text_xs()
                                        .font_bold()
                                        .child(drv_name),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .px_3()
                                .bg(sidebar_bg)
                                .border_b_1()
                                .border_color(border_color)
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .child(render_tab_btn("conn-tab-main", ConnectionModalTab::Main, ferrumdb_core::t(locale, "conn.tab.main"), cx))
                                        .child(render_tab_btn("conn-tab-general", ConnectionModalTab::General, ferrumdb_core::t(locale, "conn.tab.advanced"), cx))
                                        .child(render_tab_btn("conn-tab-props", ConnectionModalTab::DriverProperties, ferrumdb_core::t(locale, "conn.tab.driver_props"), cx)),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .when(!is_sqlite, |r| {
                                            r.child(render_tab_btn("conn-tab-ssh", ConnectionModalTab::Ssh, if form.ssh_enabled { "✓ SSH" } else { "+ SSH" }, cx))
                                                .child(render_tab_btn("conn-tab-ssl", ConnectionModalTab::Ssl, "SSL", cx))
                                        }),
                                ),
                        )
                        .child(
                            div()
                                .id("conn-modal-content")
                                .flex_1()
                                .h_full()
                                .overflow_y_scroll()
                                .p_4()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .when(is_adv_subtab, |c| {
                                    c.child(
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .gap_1()
                                            .pb_2()
                                            .border_b_1()
                                            .border_color(border_color)
                                            .children([
                                                (ferrumdb_core::t(locale, "conn.tab.general"), ConnectionModalTab::General),
                                                (ferrumdb_core::t(locale, "conn.tab.init"), ConnectionModalTab::Initialization),
                                                (ferrumdb_core::t(locale, "conn.tab.metadata"), ConnectionModalTab::Metadata),
                                                (ferrumdb_core::t(locale, "conn.tab.errors_timeouts"), ConnectionModalTab::ErrorsTimeouts),
                                                (ferrumdb_core::t(locale, "conn.tab.conn_types"), ConnectionModalTab::ConnectionTypes),
                                            ].into_iter().enumerate().map(|(ix, (lbl, t))| {
                                                let b = Button::new(("adv-subtab", ix)).xsmall().label(lbl).on_click(
                                                    cx.listener(move |this, _, _, cx| {
                                                        this.set_form_tab(t, cx);
                                                    }),
                                                );
                                                if active_tab == t { b.primary() } else { b.outline() }
                                            })),
                                    )
                                })
                .when(active_tab == ConnectionModalTab::Main, |el| {
                    el.when(is_sqlite, |el| {
                        el.child(div().text_xs().font_semibold().child(ferrumdb_core::t(locale, "conn.sqlite_file")))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().flex_1().child(Input::new(&form.path_input)))
                                    .child(
                                        Button::new("browse-sqlite-file")
                                            .icon(IconName::FolderOpen)
                                            .label(ferrumdb_core::t(locale, "conn.browse"))
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.browse_sqlite_file(window, cx);
                                            })),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .pt_2()
                                    .child(div().w(px(130.)).text_xs().text_color(muted).child(ferrumdb_core::t(locale, "conn.lbl.name")))
                                    .child(div().flex_1().child(Input::new(&form.name_input))),
                            )
                    })
                    .when(!is_sqlite, |el| {
                        el.child(div().text_xs().font_semibold().child(ferrumdb_core::t(locale, "conn.lbl.server")))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().w(px(130.)).text_xs().text_color(muted).child(ferrumdb_core::t(locale, "conn.lbl.connect_by")))
                                    .child({
                                        let b = Button::new("conn-mode-host").xsmall().label("Host").on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.set_form_connect_by_url(false, cx);
                                            }),
                                        );
                                        if !form.connect_by_url { b.primary() } else { b.outline() }
                                    })
                                    .child({
                                        let b = Button::new("conn-mode-url").xsmall().label("URL").on_click(
                                            cx.listener(|this, _, _, cx| {
                                                this.set_form_connect_by_url(true, cx);
                                            }),
                                        );
                                        if form.connect_by_url { b.primary() } else { b.outline() }
                                    }),
                            )
                            .when(form.connect_by_url || is_pg, |s| {
                                s.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(div().w(px(130.)).text_xs().text_color(muted).child("URL:"))
                                        .child(div().flex_1().child(Input::new(&form.url_input))),
                                )
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().w(px(130.)).text_xs().text_color(muted).child("Host:"))
                                    .child(div().flex_1().child(Input::new(&form.host_input)))
                                    .child(div().text_xs().text_color(muted).child("Porta:"))
                                    .child(div().w(px(110.)).child(Input::new(&form.port_input))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().w(px(130.)).text_xs().text_color(muted).child("Banco de dados:"))
                                    .child(div().flex_1().child(Input::new(&form.database_input)))
                                    .child(
                                        Button::new("toggle-show-all-dbs")
                                            .xsmall()
                                            .label(if form.show_all_databases {
                                                "☑ Exibir todos os bancos"
                                            } else {
                                                "☐ Exibir todos os bancos"
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.toggle_form_show_all_databases(cx);
                                            })),
                                    ),
                            )
                            .child(div().text_xs().font_semibold().pt_2().child(ferrumdb_core::t(locale, "conn.lbl.auth")))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().w(px(130.)).text_xs().text_color(muted).child(ferrumdb_core::t(locale, "conn.lbl.username")))
                                    .child(div().flex_1().child(Input::new(&form.user_input))),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(div().w(px(130.)).text_xs().text_color(muted).child(ferrumdb_core::t(locale, "conn.lbl.password")))
                                    .when(!form.ask_password, |el| {
                                        el.child(div().flex_1().child(Input::new(&form.password_input)))
                                    })
                                    .when(form.ask_password, |el| {
                                        el.child(
                                            div()
                                                .flex_1()
                                                .text_xs()
                                                .text_color(muted)
                                                .child(ferrumdb_core::t(locale, "conn.lbl.ask_password")),
                                        )
                                    })
                                    .child(
                                        Button::new("toggle-ask-password")
                                            .xsmall()
                                            .label(if !form.ask_password {
                                                ferrumdb_core::t(locale, "conn.lbl.save_password_on")
                                            } else {
                                                ferrumdb_core::t(locale, "conn.lbl.save_password_off")
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.toggle_form_ask_password(cx);
                                            })),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .pt_2()
                                    .child(div().w(px(130.)).text_xs().text_color(muted).child(ferrumdb_core::t(locale, "conn.lbl.name")))
                                    .child(div().flex_1().child(Input::new(&form.name_input))),
                            )
                    })
                })
                .when(active_tab == ConnectionModalTab::General, |el| {
                    el.child(Input::new(&form.name_input))
                        .child(Input::new(&form.description_input))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .gap_1p5()
                                .child(div().text_xs().text_color(muted).child(ferrumdb_core::t(locale, "conn.lbl.conn_type")))
                                .children(
                                    [
                                        ConnectionType::Dev,
                                        ConnectionType::Test,
                                        ConnectionType::Prod,
                                    ]
                                    .into_iter()
                                    .enumerate()
                                    .map(|(i, ct)| {
                                        let selected = conn_type == ct;
                                        let badge = match ct {
                                            ConnectionType::Dev => "●",
                                            ConnectionType::Test => "●",
                                            ConnectionType::Prod => "●",
                                        };
                                        let dot_color = match ct {
                                            ConnectionType::Dev => rgb(0x2563eb),
                                            ConnectionType::Test => rgb(0x16a34a),
                                            ConnectionType::Prod => rgb(0xdc2626),
                                        };
                                        let btn = Button::new(("conn-type-btn", i))
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap_1()
                                                    .child(div().text_color(dot_color).child(badge))
                                                    .child(ct.display_name()),
                                            );
                                        if selected { btn.primary() } else { btn.ghost() }.on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.set_form_connection_type(ct, cx);
                                            }),
                                        )
                                    }),
                                )
                                .child(
                                    Button::new("open-conn-types-tab")
                                        .ghost()
                                        .icon(IconName::Settings)
                                        .tooltip(ferrumdb_core::t(locale, "conn.tooltip.conn_types"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.set_form_tab(
                                                ConnectionModalTab::ConnectionTypes,
                                                cx,
                                            );
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .items_center()
                                .gap_2()
                                .child(div().text_xs().text_color(muted).child(ferrumdb_core::t(locale, "conn.lbl.security")))
                                .child(
                                    Button::new("toggle-read-only")
                                        .label(if is_read_only {
                                            ferrumdb_core::t(locale, "conn.lbl.ro_on")
                                        } else {
                                            ferrumdb_core::t(locale, "conn.lbl.ro_off")
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.toggle_form_read_only(cx);
                                        })),
                                )
                                .child(
                                    Button::new("toggle-block-ddl")
                                        .label(if block_ddl {
                                            "✓ Bloquear DDL"
                                        } else {
                                            "Bloquear DDL"
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.toggle_form_block_ddl(cx);
                                        })),
                                )
                                .child(
                                    Button::new("toggle-block-dml")
                                        .label(if block_dml {
                                            "✓ Bloquear DML"
                                        } else {
                                            "Bloquear DML"
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.toggle_form_block_dml(cx);
                                        })),
                                )
                                .child(
                                    Button::new("toggle-block-export")
                                        .label(if block_export {
                                            "✓ Bloquear Export"
                                        } else {
                                            "Bloquear Export"
                                        })
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.toggle_form_block_export(cx);
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .flex_wrap()
                                .gap_1p5()
                                .child(div().text_xs().text_color(muted).child("Pasta / Projeto:"))
                                .children(projects.iter().enumerate().map(|(i, p)| {
                                    let selected = form.project == *p;
                                    let proj_name = p.clone();
                                    let btn = Button::new(("conn-proj", i)).label(p.clone());
                                    if selected { btn.primary() } else { btn.ghost() }.on_click(
                                        cx.listener(move |this, _, _, cx| {
                                            this.set_form_project(proj_name.clone(), cx);
                                        }),
                                    )
                                })),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(muted)
                                        .child("Limite de linhas (override):"),
                                )
                                .child(div().w(px(140.)).child(Input::new(&form.max_rows_override_input).small()))
                                .child(
                                    Button::new("reset-max-rows-override")
                                        .ghost()
                                        .xsmall()
                                        .label(ferrumdb_core::t(locale, "conn.btn.restore_inheritance"))
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.connection_form.max_rows_override_input.update(
                                                cx,
                                                |i, cx| i.set_value("", window, cx),
                                            );
                                            cx.notify();
                                        })),
                                ),
                        )
                })
                .when(active_tab == ConnectionModalTab::ConnectionTypes, |el| {
                    let types_list = [
                        (
                            ConnectionType::Dev,
                            ferrumdb_core::t(locale, "conn.type.dev"),
                            ferrumdb_core::t(locale, "conn.type.dev_desc"),
                            None,
                        ),
                        (
                            ConnectionType::Test,
                            ferrumdb_core::t(locale, "conn.type.test"),
                            ferrumdb_core::t(locale, "conn.type.test_desc"),
                            Some(rgba(0x16a34a22)),
                        ),
                        (
                            ConnectionType::Prod,
                            ferrumdb_core::t(locale, "conn.type.prod"),
                            ferrumdb_core::t(locale, "conn.type.prod_desc"),
                            Some(rgba(0xdc262622)),
                        ),
                    ];
                    el.child(
                        div()
                            .flex()
                            .flex_col()
                            .rounded_md()
                            .border_1()
                            .border_color(border_color)
                            .overflow_hidden()
                            .children(types_list.into_iter().enumerate().map(
                                |(i, (ct, title, desc, tint))| {
                                    let selected = conn_type == ct;
                                    let row_bg = if selected {
                                        rgba(0x2563eb28)
                                    } else {
                                        tint.unwrap_or_else(|| rgba(0x00000000))
                                    };
                                    div()
                                        .id(("conn-type-row", i))
                                        .flex()
                                        .items_center()
                                        .gap_3()
                                        .px_3()
                                        .py_1p5()
                                        .bg(row_bg)
                                        .border_b_1()
                                        .border_color(border_color)
                                        .text_xs()
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.set_form_connection_type(ct, cx);
                                        }))
                                        .child(div().w(px(120.)).font_semibold().child(title))
                                        .child(div().flex_1().text_color(muted).child(desc))
                                },
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .pt_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(muted)
                                    .child(ferrumdb_core::tf(
                                        locale,
                                        "conn.type.settings",
                                        &[("type", conn_type.display_name())],
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap_2()
                                    .child(
                                        Button::new("ct-confirm-sql")
                                            .label(if confirm_sql {
                                                ferrumdb_core::t(locale, "conn.type.confirm_sql_on")
                                            } else {
                                                ferrumdb_core::t(locale, "conn.type.confirm_sql_off")
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.toggle_form_confirm_sql(cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("ct-confirm-data")
                                            .label(if confirm_data {
                                                ferrumdb_core::t(locale, "conn.type.confirm_data_on")
                                            } else {
                                                ferrumdb_core::t(locale, "conn.type.confirm_data_off")
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.toggle_form_confirm_data(cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("ct-auto-commit")
                                            .label(if !auto_begin {
                                                ferrumdb_core::t(locale, "conn.type.auto_commit_on")
                                            } else {
                                                ferrumdb_core::t(locale, "conn.type.auto_commit_off")
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.toggle_form_auto_begin(cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("ct-read-only")
                                            .label(if is_read_only {
                                                ferrumdb_core::t(locale, "conn.lbl.ro_on")
                                            } else {
                                                ferrumdb_core::t(locale, "conn.lbl.ro_off")
                                            })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.toggle_form_read_only(cx);
                                            })),
                                    ),
                            ),
                    )
                })
                .when(active_tab == ConnectionModalTab::Ssl, |el| {
                    let ssl = form.ssl_mode;
                    if is_sqlite {
                        el.child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .py_2()
                                .child(ferrumdb_core::t(locale, "conn.ssl.sqlite_note")),
                        )
                    } else {
                        let profiles = network_profiles.to_vec();
                        el.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(render_network_profiles_bar(
                                    "conn-ssl",
                                    profiles,
                                    muted,
                                    cx.theme().border,
                                    cx,
                                ))
                                .child(div().text_xs().text_color(muted).child("Modo SSL:"))
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            Button::new("ssl-disable")
                                                .label(if ssl == SslMode::Disable {
                                                    "• Disable"
                                                } else {
                                                    "Disable"
                                                })
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.set_form_ssl_mode(SslMode::Disable, cx);
                                                })),
                                        )
                                        .child(
                                            Button::new("ssl-prefer")
                                                .label(if ssl == SslMode::Prefer {
                                                    "• Prefer"
                                                } else {
                                                    "Prefer"
                                                })
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.set_form_ssl_mode(SslMode::Prefer, cx);
                                                })),
                                        )
                                        .child(
                                            Button::new("ssl-require")
                                                .label(if ssl == SslMode::Require {
                                                    "• Require"
                                                } else {
                                                    "Require"
                                                })
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.set_form_ssl_mode(SslMode::Require, cx);
                                                })),
                                        )
                                        .child(
                                            Button::new("ssl-verify-ca")
                                                .label(if ssl == SslMode::VerifyCa {
                                                    "• Verify-CA"
                                                } else {
                                                    "Verify-CA"
                                                })
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.set_form_ssl_mode(SslMode::VerifyCa, cx);
                                                })),
                                        )
                                        .child(
                                            Button::new("ssl-verify-full")
                                                .label(if ssl == SslMode::VerifyFull {
                                                    "• Verify-Full"
                                                } else {
                                                    "Verify-Full"
                                                })
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.set_form_ssl_mode(SslMode::VerifyFull, cx);
                                                })),
                                        ),
                                )
                                .child(Input::new(&form.ssl_ca_input))
                                .child(Input::new(&form.ssl_cert_input))
                                .child(Input::new(&form.ssl_key_input)),
                        )
                    }
                })
                .when(active_tab == ConnectionModalTab::Ssh, |el| {
                    let ssh_on = form.ssh_enabled;
                    let profiles = network_profiles.to_vec();
                    el.child(render_network_profiles_bar(
                        "conn-ssh",
                        profiles,
                        muted,
                        cx.theme().border,
                        cx,
                    ))
                    .child(
                        Button::new("toggle-ssh-tunnel")
                            .label(if ssh_on {
                                ferrumdb_core::t(locale, "conn.ssh.use_on")
                            } else {
                                ferrumdb_core::t(locale, "conn.ssh.use_off")
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.toggle_form_ssh(cx);
                            })),
                    )
                    .when(ssh_on, |s| {
                        s.child(Input::new(&form.ssh_host_input))
                            .child(Input::new(&form.ssh_port_input))
                            .child(Input::new(&form.ssh_user_input))
                            .child(Input::new(&form.ssh_key_input))
                            .child(Input::new(&form.ssh_passphrase_input))
                            .child(Input::new(&form.ssh_local_port_input))
                    })
                })
                .when(active_tab == ConnectionModalTab::DriverProperties, |el| {
                    el.child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(ferrumdb_core::t(locale, "conn.drv_props.header")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().flex_1().child(Input::new(&form.prop_key_input)))
                            .child(div().flex_1().child(Input::new(&form.prop_val_input)))
                            .child(
                                Button::new("add-driver-prop")
                                    .primary()
                                    .small()
                                    .label(ferrumdb_core::t(locale, "conn.drv_props.add"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.add_form_driver_property(window, cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .rounded_sm()
                            .border_1()
                            .border_color(border_color)
                            .when(form.prop_entries.is_empty(), |box_el| {
                                box_el.child(
                                    div()
                                        .p_2()
                                        .text_xs()
                                        .text_color(muted)
                                        .child(ferrumdb_core::t(locale, "conn.drv_props.empty")),
                                )
                            })
                            .children(form.prop_entries.iter().enumerate().map(|(i, (k, v))| {
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px_2()
                                    .py_1()
                                    .border_b_1()
                                    .border_color(border_color)
                                    .text_xs()
                                    .child(format!("{k} = {v}"))
                                    .child(
                                        Button::new(("rm-driver-prop", i))
                                            .ghost()
                                            .small()
                                            .icon(IconName::Trash)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.remove_form_driver_property(i, cx);
                                            })),
                                    )
                            })),
                    )
                })
                .when(active_tab == ConnectionModalTab::Initialization, |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(div().text_xs().text_color(muted).child(ferrumdb_core::t(locale, "conn.init.isolation")))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap_1()
                                    .children(
                                        [
                                            IsolationLevel::DriverDefault,
                                            IsolationLevel::ReadUncommitted,
                                            IsolationLevel::ReadCommitted,
                                            IsolationLevel::RepeatableRead,
                                            IsolationLevel::Serializable,
                                        ]
                                        .into_iter()
                                        .enumerate()
                                        .map(|(i, iso)| {
                                            let selected = isolation_level == iso;
                                            let btn = Button::new(("iso-lvl", i))
                                                .small()
                                                .label(iso.display_name());
                                            if selected { btn.primary() } else { btn.ghost() }
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.set_form_isolation_level(iso, cx);
                                                }))
                                        }),
                                    ),
                            ),
                    )
                    .child(Input::new(&form.bootstrap_input))
                    .child(Input::new(&form.keep_alive_input))
                })
                .when(active_tab == ConnectionModalTab::Metadata, |el| {
                    el.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().text_xs().text_color(muted).child(ferrumdb_core::t(locale, "conn.meta.nav_view")))
                            .children(
                                [NavigatorViewMode::Simple, NavigatorViewMode::Advanced]
                                    .into_iter()
                                    .enumerate()
                                    .map(|(i, vm)| {
                                        let selected = navigator_view == vm;
                                        let btn = Button::new(("nav-view-mode", i))
                                            .small()
                                            .label(vm.display_name());
                                        if selected { btn.primary() } else { btn.ghost() }.on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.set_form_navigator_view(vm, cx);
                                            }),
                                        )
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(ferrumdb_core::t(locale, "conn.meta.filters_hint")),
                    )
                    .child(Input::new(&form.filter_include_input))
                    .child(Input::new(&form.filter_exclude_input))
                })
                .when(active_tab == ConnectionModalTab::ErrorsTimeouts, |el| {
                    el.child(Input::new(&form.connect_timeout_input))
                        .child(Input::new(&form.query_timeout_input))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(div().text_xs().text_color(muted).child("Em erro de script:"))
                                .children(
                                    [
                                        ScriptErrorPolicy::StopOnError,
                                        ScriptErrorPolicy::ContinueOnError,
                                    ]
                                    .into_iter()
                                    .enumerate()
                                    .map(|(i, pol)| {
                                        let selected = script_error_policy == pol;
                                        let btn = Button::new(("err-pol", i))
                                            .small()
                                            .label(pol.display_name());
                                        if selected { btn.primary() } else { btn.ghost() }.on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.set_form_script_error_policy(pol, cx);
                                            }),
                                        )
                                    }),
                                ),
                        )
                })
                .when_some(test_status, |el, (ok, msg)| {
                    el.child(
                        div()
                            .px_2()
                            .py_1()
                            .rounded_sm()
                            .border_1()
                            .border_color(if ok { success_color } else { danger_color })
                            .text_xs()
                            .text_color(if ok { success_color } else { danger_color })
                            .child(msg),
                    )
                })
                        )
                        .into_any_element()
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px_4()
                        .py_2p5()
                        .bg(sidebar_bg)
                        .border_t_1()
                        .border_color(border_color)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .when(!show_wizard_step1, |l| {
                                    l.child(
                                        Button::new("test-connection")
                                            .label(ferrumdb_core::t(locale, "conn.btn.test"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.test_connection_from_form(cx);
                                            })),
                                    )
                                })
                                .when(form.editing_id.is_none(), |l| {
                                    l.child(
                                        Button::new("create-demo-connection")
                                            .icon(IconName::Database)
                                            .label(ferrumdb_core::t(locale, "conn.btn.demo"))
                                            .tooltip(ferrumdb_core::t(locale, "conn.btn.demo_tip"))
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.create_demo_connection(window, cx);
                                            })),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .when(form.editing_id.is_none(), |r| {
                                    r.child(
                                        Button::new("wizard-back")
                                            .outline()
                                            .label(ferrumdb_core::t(locale, "conn.btn.back"))
                                            .when(show_wizard_step1, |b| b.disabled(true))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.set_form_wizard_step(0, cx);
                                            })),
                                    )
                                    .child(
                                        Button::new("wizard-next")
                                            .outline()
                                            .label(ferrumdb_core::t(locale, "conn.btn.next"))
                                            .when(!show_wizard_step1, |b| b.disabled(true))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.set_form_wizard_step(1, cx);
                                            })),
                                    )
                                })
                                .child(
                                    Button::new("cancel-connection")
                                        .outline()
                                        .label(ferrumdb_core::t(locale, "common.cancel"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.close_connection_form(cx);
                                        })),
                                )
                                .child(
                                    Button::new("create-connection")
                                        .primary()
                                        .label(if form.editing_id.is_some() {
                                            ferrumdb_core::t(locale, "common.save")
                                        } else {
                                            ferrumdb_core::t(locale, "conn.btn.finish")
                                        })
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.create_connection_from_form(window, cx);
                                        })),
                                ),
                        ),
                ),
        )
}

/// Renders the DBeaver-style "New Project" / "Rename Project" modal dialog.
pub fn render_project_modal(
    input: &Entity<InputState>,
    error: Option<&str>,
    renaming: Option<&str>,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let locale = crate::app::current_locale(cx);
    let border_color = theme.border;
    let bg = theme.background;
    let fg = theme.foreground;
    let muted = theme.muted_foreground;
    let danger_color = theme.danger;
    let err_msg = error.map(str::to_string);
    let is_rename = renaming.is_some();

    div()
        .id("project-modal-backdrop")
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(gpui_kit::black().opacity(0.45))
        .occlude()
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_project_modal(cx);
        }))
        .child(
            div()
                .id("project-modal-card")
                .w(px(360.))
                .flex()
                .flex_col()
                .gap_3()
                .p_5()
                .rounded_lg()
                .border_1()
                .border_color(border_color)
                .bg(bg)
                .text_color(fg)
                .shadow_lg()
                .on_click(|_, _, cx| {
                    cx.stop_propagation();
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pb_2()
                        .border_b_1()
                        .border_color(border_color)
                        .child(div().text_base().font_semibold().child(if is_rename {
                            "Renomear Projeto"
                        } else {
                            "Novo Projeto"
                        }))
                        .child(
                            div()
                                .id("close-project-modal")
                                .text_sm()
                                .text_color(muted)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_project_modal(cx);
                                }))
                                .child("✕"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            div().text_xs().text_color(muted).child(
                                ferrumdb_core::t(locale, "conn.project.hint"),
                            ),
                        )
                        .child(Input::new(input)),
                )
                .when_some(err_msg, |el, msg| {
                    el.child(div().text_xs().text_color(danger_color).child(msg))
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .pt_2()
                        .border_t_1()
                        .border_color(border_color)
                        .child(Button::new("cancel-project").label("Cancelar").on_click(
                            cx.listener(|this, _, _, cx| {
                                this.close_project_modal(cx);
                            }),
                        ))
                        .child(
                            Button::new("create-project")
                                .primary()
                                .label(if is_rename { "Salvar" } else { "Criar Projeto" })
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.create_project_from_modal(cx);
                                })),
                        ),
                ),
        )
}

pub fn render_password_prompt_modal(
    conn_name: &str,
    input: &Entity<InputState>,
    cx: &Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let locale = crate::app::current_locale(cx);
    let border_color = theme.border;
    let bg = theme.background;
    let fg = theme.foreground;
    let muted = theme.muted_foreground;

    div()
        .id("password-prompt-backdrop")
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(gpui_kit::black().opacity(0.45))
        .occlude()
        .on_click(cx.listener(|this, _, _, cx| {
            this.close_password_prompt(cx);
        }))
        .child(
            div()
                .id("password-prompt-card")
                .w(px(360.))
                .flex()
                .flex_col()
                .gap_3()
                .p_5()
                .rounded_lg()
                .border_1()
                .border_color(border_color)
                .bg(bg)
                .text_color(fg)
                .shadow_lg()
                .on_click(|_, _, cx| {
                    cx.stop_propagation();
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pb_2()
                        .border_b_1()
                        .border_color(border_color)
                        .child(
                            div()
                                .text_base()
                                .font_semibold()
                                .child(ferrumdb_core::t(locale, "conn.pwd.title")),
                        )
                        .child(
                            div()
                                .id("close-password-prompt")
                                .text_sm()
                                .text_color(muted)
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_password_prompt(cx);
                                }))
                                .child("✕"),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .child(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child(ferrumdb_core::tf(locale, "conn.pwd.prompt", &[("name", conn_name)])),
                        )
                        .child(Input::new(input)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_end()
                        .gap_2()
                        .pt_2()
                        .border_t_1()
                        .border_color(border_color)
                        .child(
                            Button::new("cancel-password-prompt")
                                .label(ferrumdb_core::t(locale, "common.cancel"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.close_password_prompt(cx);
                                })),
                        )
                        .child(
                            Button::new("submit-password-prompt")
                                .primary()
                                .label(ferrumdb_core::t(locale, "conn.pwd.connect"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.submit_password_prompt(window, cx);
                                })),
                        ),
                ),
        )
}

/// Structured information displayed in the connection failure dialog.
#[derive(Debug, Clone)]
pub struct ConnectionErrorInfo {
    pub connection_id: ferrumdb_core::ConnectionId,
    pub connection_name: String,
    pub driver: String,
    pub target: String,
    pub summary: String,
    pub details: String,
}

/// Maps a raw driver/network error string to a user-friendly Portuguese summary.
pub fn classify_connection_error(
    err: &str,
    is_ssh: bool,
    locale: ferrumdb_core::UiLocale,
) -> &'static str {
    let lower = err.to_lowercase();
    if is_ssh {
        if lower.contains("permission denied")
            || lower.contains("publickey")
            || lower.contains("passphrase")
        {
            return ferrumdb_core::t(locale, "conn.err.ssh_auth");
        }
        if lower.contains("host key verification failed") || lower.contains("known_hosts") {
            return ferrumdb_core::t(locale, "conn.err.ssh_host_key");
        }
        if lower.contains("tempo limite") || lower.contains("timed out") {
            return ferrumdb_core::t(locale, "conn.err.ssh_timeout");
        }
        return ferrumdb_core::t(locale, "conn.err.ssh_generic");
    }
    if lower.contains("connection refused") || lower.contains("recusada") {
        ferrumdb_core::t(locale, "conn.err.refused")
    } else if lower.contains("timed out") || lower.contains("timeout") {
        ferrumdb_core::t(locale, "conn.err.timeout")
    } else if lower.contains("password authentication failed")
        || lower.contains("access denied")
        || lower.contains("authentication")
        || lower.contains("invalid password")
        || lower.contains("28p01")
    {
        ferrumdb_core::t(locale, "conn.err.auth")
    } else if lower.contains("does not exist") || lower.contains("unknown database") {
        ferrumdb_core::t(locale, "conn.err.db_not_found")
    } else if lower.contains("no such host")
        || lower.contains("failed to lookup")
        || lower.contains("name or service not known")
        || lower.contains("dns")
    {
        ferrumdb_core::t(locale, "conn.err.host_not_found")
    } else if lower.contains("certificate")
        || lower.contains("self-signed")
        || lower.contains("unknown ca")
        || lower.contains("hostname")
    {
        ferrumdb_core::t(locale, "conn.err.ssl_cert")
    } else if lower.contains("tls") || lower.contains("ssl") {
        ferrumdb_core::t(locale, "conn.err.ssl_generic")
    } else if lower.contains("no such file") || lower.contains("unable to open database") {
        ferrumdb_core::t(locale, "conn.err.file_not_found")
    } else {
        ferrumdb_core::t(locale, "conn.err.generic")
    }
}

/// Renders an organized modal dialog explaining why a database connection failed.
pub fn render_connection_error_modal(
    info: &ConnectionErrorInfo,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let locale = crate::app::current_locale(cx);
    let bg = theme.background;
    let sidebar_bg = theme.sidebar;
    let border_color = theme.border;
    let muted = theme.muted_foreground;
    let conn_id = info.connection_id;
    let copy_report = ferrumdb_core::tf(
        locale,
        "conn.err.report",
        &[
            ("name", &info.connection_name),
            ("driver", &info.driver),
            ("target", &info.target),
            ("summary", &info.summary),
            ("details", &info.details),
        ],
    );

    div()
        .id("conn-error-backdrop")
        .absolute()
        .inset_0()
        .bg(rgba(0x00000066))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(|this, _, _, cx| {
            this.connection_error_modal = None;
            cx.notify();
        }))
        .child(
            div()
                .id("conn-error-card")
                .w(px(520.))
                .bg(bg)
                .border_1()
                .border_color(border_color)
                .rounded_lg()
                .shadow_lg()
                .p_4()
                .flex()
                .flex_col()
                .gap_3()
                .on_click(|_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pb_2()
                        .border_b_1()
                        .border_color(border_color)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    div()
                                        .w(px(22.))
                                        .h(px(22.))
                                        .rounded_full()
                                        .bg(rgba(0xdc262622))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            gpui_kit::component::Icon::new(IconName::X)
                                                .size_3p5()
                                                .text_color(rgb(0xdc2626)),
                                        ),
                                )
                                .child(div().text_sm().font_semibold().child(ferrumdb_core::t(locale, "conn.err.title"))),
                        )
                        .child(
                            Button::new("conn-error-close-x")
                                .ghost()
                                .small()
                                .icon(IconName::X)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.connection_error_modal = None;
                                    cx.notify();
                                })),
                        ),
                )
                .child(
                    div()
                        .rounded_md()
                        .border_1()
                        .border_color(border_color)
                        .bg(sidebar_bg)
                        .p_3()
                        .flex()
                        .flex_col()
                        .gap_1p5()
                        .text_xs()
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(div().w(px(72.)).text_color(muted).child(ferrumdb_core::t(locale, "conn.err.connection")))
                                .child(
                                    div()
                                        .font_semibold()
                                        .child(format!("{} ({})", info.connection_name, info.driver)),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(div().w(px(72.)).text_color(muted).child(ferrumdb_core::t(locale, "conn.err.target")))
                                .child(div().child(info.target.clone())),
                        )
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(div().w(px(72.)).text_color(muted).child(ferrumdb_core::t(locale, "conn.err.reason")))
                                .child(
                                    div()
                                        .flex_1()
                                        .font_semibold()
                                        .text_color(rgb(0xdc2626))
                                        .child(info.summary.clone()),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(muted)
                                .child(ferrumdb_core::t(locale, "conn.err.details")),
                        )
                        .child(
                            div()
                                .rounded_md()
                                .border_1()
                                .border_color(border_color)
                                .bg(sidebar_bg)
                                .p_2p5()
                                .max_h(px(160.))
                                .font_family("monospace")
                                .text_xs()
                                .child(info.details.clone()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pt_2()
                        .border_t_1()
                        .border_color(border_color)
                        .child(
                            Button::new("conn-error-copy")
                                .outline()
                                .small()
                                .icon(IconName::Copy)
                                .label(ferrumdb_core::t(locale, "conn.err.copy"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.copy_text_to_clipboard(
                                        copy_report.clone(),
                                        ferrumdb_core::t(locale, "conn.err.copied"),
                                        cx,
                                    );
                                })),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(
                                    Button::new("conn-error-edit")
                                        .outline()
                                        .small()
                                        .icon(IconName::Pencil)
                                        .label(ferrumdb_core::t(locale, "conn.err.edit"))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.connection_error_modal = None;
                                            this.edit_connection(conn_id, window, cx);
                                        })),
                                )
                                .child(
                                    Button::new("conn-error-close")
                                        .primary()
                                        .small()
                                        .label(ferrumdb_core::t(locale, "common.close"))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.connection_error_modal = None;
                                            cx.notify();
                                        })),
                                ),
                        ),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::classify_connection_error;

    #[test]
    fn classifies_common_connection_failures() {
        let l = ferrumdb_core::UiLocale::PtBr;
        assert!(classify_connection_error("tcp connect: Connection refused", false, l).contains("recusada"));
        assert!(classify_connection_error("password authentication failed for user", false, l).contains("autenticação"));
        assert!(classify_connection_error("database \"foo\" does not exist", false, l).contains("não encontrado"));
        assert!(classify_connection_error("ssh handshake failed", true, l).contains("SSH"));
    }
}
