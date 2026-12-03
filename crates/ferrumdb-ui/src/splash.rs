use gpui_kit::component::StyledExt as _;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Shown before the main window is constructed and removed once it opens.
pub struct SplashScreen {
    error: Option<String>,
}

impl SplashScreen {
    pub fn new() -> Self {
        Self { error: None }
    }

    pub fn show_error(&mut self, error: String) {
        self.error = Some(error);
    }

    pub fn window_options(cx: &App) -> WindowOptions {
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(480.), px(260.)),
                cx,
            ))),
            titlebar: Some(TitlebarOptions {
                title: Some("FerrumDB".into()),
                ..Default::default()
            }),
            is_resizable: false,
            is_minimizable: false,
            app_id: Some("ferrumdb-ui".into()),
            ..Default::default()
        }
    }
}

impl Render for SplashScreen {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let error = self.error.clone();
        let locale = ferrumdb_core::UiLocale::detect_system();
        div()
            .size_full()
            .bg(rgb(0x101827))
            .text_color(rgb(0xf8fafc))
            .flex()
            .flex_col()
            .justify_between()
            .p_8()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .size(px(56.))
                            .rounded_lg()
                            .bg(rgb(0x2563eb))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(32.))
                            .font_bold()
                            .child("F"),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_size(px(28.)).font_semibold().child("FerrumDB"))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(0x94a3b8))
                                    .child(ferrumdb_core::t(locale, "splash.tagline")),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .when(error.is_none(), |row| {
                        row.child(Spinner::new().color(rgb(0x38bdf8).into()))
                    })
                    .child(
                        div()
                            .text_sm()
                            .text_color(if error.is_some() {
                                rgb(0xfca5a5)
                            } else {
                                rgb(0xcbd5e1)
                            })
                            .child(
                                error.unwrap_or_else(|| ferrumdb_core::t(locale, "splash.loading").into()),
                            ),
                    ),
            )
    }
}
