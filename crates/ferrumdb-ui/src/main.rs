use ferrumdb_core::{ConnectionConfig, DriverRegistry};
use ferrumdb_drivers::register_builtin_drivers;
use gpui_kit::component::Root;
use gpui_kit::*;

struct FerrumDbApp {
    supported_drivers: Vec<String>,
}

impl FerrumDbApp {
    fn new(_window: &mut Window, _cx: &mut Context<Self>) -> Self {
        let mut registry = DriverRegistry::new();
        register_builtin_drivers(&mut registry);

        let supported_drivers = registry
            .supported_drivers()
            .into_iter()
            .map(|d| d.display_name().to_string())
            .collect();

        // Placeholder config ready for the connection manager view.
        let _default_cfg = ConnectionConfig::sqlite_in_memory("Local Scratchpad");

        Self { supported_drivers }
    }
}

impl Render for FerrumDbApp {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let drivers_label = format!("Drivers registrados: {}", self.supported_drivers.join(", "));

        div()
            .flex()
            .flex_col()
            .size_full()
            .child(
                div()
                    .p_3()
                    .child("FerrumDB — Workbench (gpui-kit)"),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .child(
                        div()
                            .w_64()
                            .p_3()
                            .child("Database Navigator")
                            .child(div().pt_2().child(drivers_label)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .p_3()
                            .child("SQL Editor & Results Area"),
                    ),
            )
    }
}

fn main() {
    gpui_kit::application().run(|cx| {
        gpui_kit::init(cx);

        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            let app = cx.new(|cx| FerrumDbApp::new(window, cx));
            cx.new(|cx| Root::new(app, window, cx))
        })
        .expect("failed to open FerrumDB window");
    });
}
