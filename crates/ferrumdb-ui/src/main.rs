mod app;
mod connection_dialog;
mod demo;
mod history_panel;
mod navigator;
mod result_table;
mod tabs;
mod toolbar;

use app::FerrumDbApp;
use gpui_kit::component::Root;
use gpui_kit::*;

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
