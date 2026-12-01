#![recursion_limit = "512"]

mod actions_connection;
mod actions_query;
mod actions_schema;
mod alter_column_modal;
mod app;
mod compare_panel;
mod connection_dialog;
mod create_table_modal;
mod dashboard_panel;
mod demo;
mod editor_panel;
mod erd_panel;
mod export_modal;
mod history_panel;
mod import_modal;
mod navigator;
mod param_dialog;
mod preferences_modal;
mod quick_search;
mod result_table;
mod results_panel;
mod snippets_panel;
mod sql_completion;
mod structure_panel;
mod tabs;
mod toolbar;
mod value_inspector;
mod value_modal;

use app::FerrumDbApp;
use gpui_kit::component::scroll::ScrollbarMode;
use gpui_kit::component::{Root, Theme};
use gpui_kit::*;

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            Theme::set_scrollbar_mode(ScrollbarMode::Always, cx);
            if Theme::global(cx).font_family == ".SystemUIFont" {
                let installed = cx.text_system().all_font_names();
                for candidate in [
                    "Noto Sans",
                    "Ubuntu",
                    "Inter",
                    "Cantarell",
                    "DejaVu Sans",
                    "Liberation Sans",
                ] {
                    if installed.iter().any(|f| f == candidate) {
                        Theme::global_mut(cx).font_family = candidate.into();
                        break;
                    }
                }
            }

            let options = WindowOptions {
                window_min_size: Some(size(px(800.), px(560.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("FerrumDB".into()),
                    ..Default::default()
                }),
                window_decorations: Some(WindowDecorations::Server),
                ..Default::default()
            };

            gpui_kit::open_window(options, cx, |window, cx| {
                let app = cx.new(|cx| FerrumDbApp::new(window, cx));
                cx.new(|cx| Root::new(app, window, cx))
            })
            .expect("failed to open FerrumDB window");
        });
}
