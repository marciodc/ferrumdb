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
mod splash;
mod sql_completion;
mod structure_modals;
mod structure_panel;
mod tabs;
mod tasks_panel;
mod toolbar;
mod transfer_modal;
mod value_inspector;
mod value_modal;

use app::FerrumDbApp;
use gpui_kit::component::scroll::ScrollbarMode;
use gpui_kit::component::{Root, Theme, TitleBar};
use gpui_kit::*;
use splash::SplashScreen;
use std::time::Duration;

fn main() {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            Theme::set_scrollbar_mode(ScrollbarMode::Always, cx);
            if Theme::global(cx).font_family == ".SystemUIFont" {
                let installed = cx.text_system().all_font_names();
                for candidate in [
                    "Ubuntu",
                    "Inter",
                    "Cantarell",
                    "Liberation Sans",
                    "DejaVu Sans",
                    "Noto Sans",
                ] {
                    if installed.iter().any(|f| f == candidate) {
                        Theme::global_mut(cx).font_family = candidate.into();
                        break;
                    }
                }
            }

            let (splash_window, splash) =
                gpui_kit::open_window(SplashScreen::window_options(cx), cx, |_, cx| {
                    cx.new(|_| SplashScreen::new())
                })
                .expect("failed to open FerrumDB startup window");

            cx.spawn(async move |cx| {
                // Give the startup window a frame before constructing the main UI.
                cx.background_executor()
                    .timer(Duration::from_millis(350))
                    .await;
                cx.update(|cx| {
                    let options = WindowOptions {
                        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                            None,
                            size(px(1000.), px(700.)),
                            cx,
                        ))),
                        window_min_size: Some(size(px(800.), px(560.))),
                        ..TitleBar::window_options()
                    };
                    match gpui_kit::open_window(options, cx, |window, cx| {
                        let app = cx.new(|cx| FerrumDbApp::new(window, cx));
                        cx.new(|cx| Root::new(app, window, cx))
                    }) {
                        Ok((main_window, _)) => {
                            let _ = main_window.update(cx, |_, window, _| {
                                window.on_next_frame(move |_, cx| {
                                    cx.spawn(async move |cx| {
                                        // Let the compositor map and center the unmaximized window
                                        // before maximizing, so unmaximizing restores it centered.
                                        cx.background_executor()
                                            .timer(Duration::from_millis(150))
                                            .await;
                                        cx.update(|cx| {
                                            let _ = main_window.update(cx, |_, window, _| {
                                                if !window.is_maximized() {
                                                    window.zoom_window();
                                                }
                                            });
                                        });

                                        // Wait briefly for the window manager to apply maximization.
                                        for _ in 0..10 {
                                            cx.background_executor()
                                                .timer(Duration::from_millis(50))
                                                .await;
                                            if cx.update(|cx| {
                                                main_window
                                                    .update(cx, |_, window, _| window.is_maximized())
                                                    .unwrap_or(false)
                                            }) {
                                                break;
                                            }
                                        }
                                        cx.update(|cx| {
                                            let _ = splash_window
                                                .update(cx, |_, window, _| window.remove_window());
                                            let _ = main_window
                                                .update(cx, |_, window, _| window.activate_window());
                                        });
                                    })
                                    .detach();
                                });
                            });
                        }
                        Err(error) => {
                            splash.update(cx, |splash, cx| {
                                splash.show_error(error.to_string());
                                cx.notify();
                            });
                        }
                    }
                });
            })
            .detach();
        });
}
