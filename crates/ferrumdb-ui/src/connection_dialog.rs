use crate::app::FerrumDbApp;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::*;

/// State for the inline "New SQLite Connection" form.
pub struct ConnectionFormState {
    pub visible: bool,
    pub name_input: Entity<InputState>,
    pub path_input: Entity<InputState>,
}

impl ConnectionFormState {
    pub fn new(window: &mut Window, cx: &mut Context<FerrumDbApp>) -> Self {
        let name_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Nome da conexão (ex: Meu Projeto)")
        });
        let path_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Caminho do arquivo .db ou :memory:")
        });

        Self {
            visible: false,
            name_input,
            path_input,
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
        .child(div().text_xs().text_color(muted).child("NOVA CONEXÃO SQLITE"))
        .child(Input::new(&form.name_input))
        .child(Input::new(&form.path_input))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    Button::new("create-connection")
                        .label("Conectar")
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.create_sqlite_connection(window, cx);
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
