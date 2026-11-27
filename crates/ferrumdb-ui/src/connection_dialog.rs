use crate::app::FerrumDbApp;
use ferrumdb_core::DriverKind;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// State for the inline "New Connection" form supporting SQLite and PostgreSQL.
pub struct ConnectionFormState {
    pub visible: bool,
    pub driver: DriverKind,
    pub name_input: Entity<InputState>,
    pub path_input: Entity<InputState>,
    pub host_input: Entity<InputState>,
    pub port_input: Entity<InputState>,
    pub database_input: Entity<InputState>,
    pub user_input: Entity<InputState>,
    pub password_input: Entity<InputState>,
}

impl ConnectionFormState {
    pub fn new(window: &mut Window, cx: &mut Context<FerrumDbApp>) -> Self {
        Self {
            visible: false,
            driver: DriverKind::Sqlite,
            name_input: cx
                .new(|cx| InputState::new(window, cx).placeholder("Nome da conexão")),
            path_input: cx
                .new(|cx| InputState::new(window, cx).placeholder("Arquivo .db ou :memory:")),
            host_input: cx
                .new(|cx| InputState::new(window, cx).placeholder("Host (localhost)")),
            port_input: cx.new(|cx| InputState::new(window, cx).placeholder("Porta (5432)")),
            database_input: cx
                .new(|cx| InputState::new(window, cx).placeholder("Database")),
            user_input: cx.new(|cx| InputState::new(window, cx).placeholder("Usuário")),
            password_input: cx.new(|cx| InputState::new(window, cx).placeholder("Senha")),
        }
    }
}

/// Renders the new connection form panel when visible.
pub fn render_connection_form(
    form: &ConnectionFormState,
    cx: &mut Context<FerrumDbApp>,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let border_color = theme.border;
    let bg = theme.background;
    let muted = theme.muted_foreground;
    let is_pg = form.driver == DriverKind::PostgreSql;

    div()
        .flex()
        .flex_col()
        .gap_2()
        .p_2()
        .mb_2()
        .rounded_md()
        .border_1()
        .border_color(border_color)
        .bg(bg)
        .child(div().text_xs().text_color(muted).child("NOVA CONEXÃO"))
        .child(
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(
                    Button::new("driver-sqlite")
                        .label(if !is_pg { "• SQLite" } else { "SQLite" })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_form_driver(DriverKind::Sqlite, cx);
                        })),
                )
                .child(
                    Button::new("driver-postgres")
                        .label(if is_pg { "• PostgreSQL" } else { "PostgreSQL" })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_form_driver(DriverKind::PostgreSql, cx);
                        })),
                ),
        )
        .child(Input::new(&form.name_input))
        .when(!is_pg, |el| el.child(Input::new(&form.path_input)))
        .when(is_pg, |el| {
            el.child(Input::new(&form.host_input))
                .child(Input::new(&form.port_input))
                .child(Input::new(&form.database_input))
                .child(Input::new(&form.user_input))
                .child(Input::new(&form.password_input))
        })
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    Button::new("create-connection")
                        .label("Conectar")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.create_connection_from_form(window, cx);
                        })),
                )
                .child(
                    Button::new("cancel-connection")
                        .label("Cancelar")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_connection_form(cx);
                        })),
                ),
        )
}
